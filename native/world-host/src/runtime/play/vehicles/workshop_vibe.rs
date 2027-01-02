// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Native VibeScript evaluator for `site/world/rig-workshop.vibe`.
//! Evaluates the 17-operation bounded diagnostic, radiator cooling, and solar circuit
//! assembly state machine via `PoetSnapshot` (`crate::policy::evaluate`).

use qualia_poet_host::PoetSnapshot;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::RefCell;

pub const RIG_WORKSHOP_VIBE_URL: &str = "/world/rig-workshop.vibe";
pub const RIG_WORKSHOP_MODULE_ID: &str = "rig-workshop";

thread_local! {
    /// Live runtime-loaded `/world/rig-workshop.vibe` source (zero compile-time `include_str!` bake).
    static ACTIVE_WORKSHOP_VIBE_SOURCE: RefCell<Option<String>> = const { RefCell::new(None) };
    static WORKSHOP_VIBE_HOST: RefCell<PoetSnapshot> = RefCell::new(PoetSnapshot::default());
}

/// Replace the live `rig-workshop.vibe` source when loaded or hot-reloaded from `/world/rig-workshop.vibe`.
pub fn set_live_workshop_vibe_source(source: String) {
    if !source.trim().is_empty() {
        ACTIVE_WORKSHOP_VIBE_SOURCE.with(|s| *s.borrow_mut() = Some(source));
    }
}

/// Returns `true` when `/world/rig-workshop.vibe` is currently mounted in the vehicle runtime.
pub fn is_workshop_vibe_loaded() -> bool {
    ACTIVE_WORKSHOP_VIBE_SOURCE.with(|s| s.borrow().is_some())
}

fn eval_workshop_vibe(fn_name: &str, args: &[Value]) -> Result<Value, String> {
    ACTIVE_WORKSHOP_VIBE_SOURCE.with(|src| {
        let borrowed = src.borrow();
        let Some(source) = borrowed.as_deref() else {
            return Err("rig-workshop.vibe not yet loaded at runtime".to_string());
        };
        WORKSHOP_VIBE_HOST.with(|h| {
            let mut host = h.borrow_mut();
            crate::policy::evaluate(&mut host, source, fn_name, args)
        })
    })
}

/// Output of `rig-workshop.vibe::workshop_drive`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkshopDriveReadiness {
    pub rig_roadworthy: bool,
    pub cooling_efficiency: f64,
    pub solar_ready: bool,
}

/// Evaluates `workshop_initial(rig)` in `rig-workshop.vibe`.
pub fn eval_workshop_initial(rig_index: f64) -> Result<Value, String> {
    eval_workshop_vibe("workshop_initial", &[json!(rig_index)])
}

/// Evaluates `workshop_step(state, cmd)` in `rig-workshop.vibe`.
pub fn eval_workshop_step(state: &Value, cmd: &str) -> Result<Value, String> {
    eval_workshop_vibe("workshop_step", &[state.clone(), json!(cmd)])
}

/// Evaluates `workshop_drive(state)` in `rig-workshop.vibe`.
pub fn eval_workshop_drive(state: &Value) -> Result<WorkshopDriveReadiness, String> {
    let val = eval_workshop_vibe("workshop_drive", &[state.clone()])?;
    serde_json::from_value(val).map_err(|e| format!("workshop_drive decode error: {e}"))
}

/// Spawns a non-blocking browser fetch to load `/world/rig-workshop.vibe` and register it
/// in the vehicle runtime.
#[cfg(target_arch = "wasm32")]
pub fn spawn_rig_workshop_vibe_loader() {
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(raw) = crate::runtime::bytes(RIG_WORKSHOP_VIBE_URL, 128 * 1024).await else {
            return;
        };
        if let Ok(source) = String::from_utf8(raw) {
            let mut probe_host = PoetSnapshot::default();
            if crate::policy::evaluate(&mut probe_host, &source, "workshop_initial", &[json!(0.0)])
                .is_ok()
            {
                set_live_workshop_vibe_source(source);
            }
        }
    });
}
