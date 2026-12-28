// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Native VibeScript evaluator for `site/world/drive-simulation.vibe` (`REQ-SIM-02`).
//! Evaluates powertrain torque curves, hill-climb engine/coolant thermal load, and wildlife yield
//! advisories directly via `PoetSnapshot` (`crate::policy::evaluate`).

use qualia_core_db::vibe_host::PoetSnapshot;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::cell::RefCell;

/// Embedded canonical VibeScript driving & thermal policy (hot-reloadable at runtime on WASM).
pub const EMBEDDED_DRIVE_SIM_VIBE: &str =
    include_str!("../../../../../../site/world/drive-simulation.vibe");

thread_local! {
    static ACTIVE_DRIVE_VIBE_SOURCE: RefCell<String> = RefCell::new(EMBEDDED_DRIVE_SIM_VIBE.to_string());
    static DRIVE_VIBE_HOST: RefCell<PoetSnapshot> = RefCell::new(PoetSnapshot::default());
}

/// Replace the live `drive-simulation.vibe` source when hot-reloaded from `/world/drive-simulation.vibe`.
pub fn set_live_drive_vibe_source(source: String) {
    if !source.trim().is_empty() {
        ACTIVE_DRIVE_VIBE_SOURCE.with(|s| *s.borrow_mut() = source);
    }
}

/// Output of `drive-simulation.vibe::torque_curve_nm`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VibeTorqueCurveResult {
    pub gross_torque_nm: f64,
    pub torque_nm: f64,
    pub power_kw: f64,
    pub redline_rpm: f64,
    pub shift_up_rpm: f64,
    pub shift_down_rpm: f64,
    pub low_range_factor: f64,
}

/// Output of `drive-simulation.vibe::hill_climb_thermal_step`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VibeThermalStepResult {
    pub coolant_c: f64,
    pub oil_c: f64,
    pub thermal_load: f64,
    pub thermal_warning: bool,
    pub power_derate_factor: f64,
    pub advisory: String,
}

/// Output of `drive-simulation.vibe::wildlife_yield_advisory`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VibeWildlifeYieldResult {
    pub yield_active: bool,
    pub urgency: f64,
    pub recommended_speed_kmh: f64,
    pub deflect_strength: f64,
}

/// Evaluates `torque_curve_nm` in `drive-simulation.vibe` via `PoetSnapshot`.
pub fn eval_torque_curve(
    rig_class: &str,
    rpm: f64,
    throttle: f64,
    gear: usize,
) -> Result<VibeTorqueCurveResult, String> {
    let args = [json!(rig_class), json!(rpm), json!(throttle), json!(gear as f64)];
    let val = ACTIVE_DRIVE_VIBE_SOURCE.with(|src| {
        let source = src.borrow();
        DRIVE_VIBE_HOST.with(|h| {
            let mut host = h.borrow_mut();
            crate::policy::evaluate(&mut host, &source, "torque_curve_nm", &args)
        })
    })?;
    serde_json::from_value(val).map_err(|e| format!("torque_curve_nm decode error: {e}"))
}

/// Parameters for `eval_hill_climb_thermal`.
#[derive(Clone, Copy, Debug)]
pub struct ThermalStepParams {
    pub coolant_c: f64,
    pub oil_c: f64,
    pub grade_pct: f64,
    pub throttle: f64,
    pub speed_kmh: f64,
    pub tow_mass_kg: f64,
    pub grade_load_factor: f64,
    pub ambient_c: f64,
    pub dt_s: f64,
    pub normal_coolant_c: f64,
    pub warn_coolant_c: f64,
    pub normal_oil_c: f64,
    pub warn_oil_c: f64,
}

/// Evaluates `hill_climb_thermal_step` in `drive-simulation.vibe` via `PoetSnapshot`.
pub fn eval_hill_climb_thermal(p: ThermalStepParams) -> Result<VibeThermalStepResult, String> {
    let args = [
        json!(p.coolant_c),
        json!(p.oil_c),
        json!(p.grade_pct),
        json!(p.throttle),
        json!(p.speed_kmh),
        json!(p.tow_mass_kg),
        json!(p.grade_load_factor),
        json!(p.ambient_c),
        json!(p.dt_s),
        json!(p.normal_coolant_c),
        json!(p.warn_coolant_c),
        json!(p.normal_oil_c),
        json!(p.warn_oil_c),
    ];
    let val = ACTIVE_DRIVE_VIBE_SOURCE.with(|src| {
        let source = src.borrow();
        DRIVE_VIBE_HOST.with(|h| {
            let mut host = h.borrow_mut();
            crate::policy::evaluate(&mut host, &source, "hill_climb_thermal_step", &args)
        })
    })?;
    serde_json::from_value(val).map_err(|e| format!("hill_climb_thermal_step decode error: {e}"))
}

/// Evaluates `wildlife_yield_advisory` in `drive-simulation.vibe` via `PoetSnapshot`.
pub fn eval_wildlife_yield(
    dist_m: f64,
    closing_mps: f64,
    speed_kmh: f64,
) -> Result<VibeWildlifeYieldResult, String> {
    let args = [json!(dist_m), json!(closing_mps), json!(speed_kmh)];
    let val = ACTIVE_DRIVE_VIBE_SOURCE.with(|src| {
        let source = src.borrow();
        DRIVE_VIBE_HOST.with(|h| {
            let mut host = h.borrow_mut();
            crate::policy::evaluate(&mut host, &source, "wildlife_yield_advisory", &args)
        })
    })?;
    serde_json::from_value(val).map_err(|e| format!("wildlife_yield_advisory decode error: {e}"))
}

/// Spawns a non-blocking browser fetch to hot-reload `/world/drive-simulation.vibe` if modified.
#[cfg(target_arch = "wasm32")]
pub fn spawn_drive_simulation_vibe_loader() {
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(raw) = crate::runtime::bytes("/world/drive-simulation.vibe", 128 * 1024).await else {
            return;
        };
        if let Ok(source) = String::from_utf8(raw) {
            // Validate parse before swapping active source.
            let mut probe_host = PoetSnapshot::default();
            let probe_args = [json!("solo-car"), json!(2000.0), json!(0.5), json!(2.0)];
            if crate::policy::evaluate(&mut probe_host, &source, "torque_curve_nm", &probe_args)
                .is_ok()
            {
                set_live_drive_vibe_source(source);
            }
        }
    });
}
