// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! 60 Hz Living Ethology (`qualia-p64-runtime::EthologyMobScheduler` + real DEM `OwnedNavMesh3D`)
//! and GPU structural cohort wind sway (`SOTA-10`, `REQ-RIG-03`, Wave 4 `MAJOR #6`, `MAJOR #8`).

pub mod scheduler;
pub mod wind_cohorts;

#[cfg(test)]
mod tests;

use qualia_core_db::render::gpu::BiomeWindUniformGpu;
use std::cell::RefCell;

pub use scheduler::{
    parse_ethology_cartridge_n3, posture_to_clip, EthologyActorRecord, EthologyCartridgeProfile,
    EthologyTelemetrySnapshot, LivingEthologyWorld, CANONICAL_COTTER_ETHOLOGY_N3,
    HABITAT_AVIAN_ARBOREAL, HABITAT_OBLIGATE_AQUATIC, HABITAT_TERRESTRIAL_DRY,
};
pub use wind_cohorts::{
    audit_monaro_radiative_balance, build_default_monaro_cohorts, derive_canopy_radiative_bps,
    WindCohortEngine, WindCohortSample, WindCohortTelemetry, MONARO_GUST_ALERT_MM_S,
};

pub(crate) struct EthologyRuntimeState {
    pub(crate) world: LivingEthologyWorld,
    pub(crate) wind: WindCohortEngine,
    #[cfg(target_arch = "wasm32")]
    pub(crate) hooks_installed: bool,
}

impl Default for EthologyRuntimeState {
    fn default() -> Self {
        let world = LivingEthologyWorld::new_cotter_default();
        let mut wind = WindCohortEngine::new_monaro_default();
        wind.gust_threshold_mm_s = world.profile().gust_alert_mm_s;
        Self {
            world,
            wind,
            #[cfg(target_arch = "wasm32")]
            hooks_installed: false,
        }
    }
}

thread_local! {
    pub(crate) static ETHOLOGY_STATE: RefCell<EthologyRuntimeState> =
        RefCell::new(EthologyRuntimeState::default());
}

/// Snapshot current 60 Hz ethology + GPU wind cohort telemetry.
pub fn current_ethology_telemetry() -> EthologyTelemetrySnapshot {
    ETHOLOGY_STATE.with(|s| {
        let st = s.borrow();
        let wt = st.wind.telemetry_snapshot();
        st.world.telemetry_snapshot(wt)
    })
}

/// Return the live `BiomeWindUniformGpu` driven by `WindCohortEngine` (for `QualiaPortal` upload).
pub fn current_biome_wind_uniform() -> BiomeWindUniformGpu {
    ETHOLOGY_STATE.with(|s| s.borrow().wind.last_uniform)
}

/// Mark that `current_biome_wind_uniform()` was genuinely uploaded to `QualiaPortal`.
pub fn mark_gpu_wind_uniform_uploaded() {
    ETHOLOGY_STATE.with(|s| s.borrow_mut().wind.mark_gpu_uploaded());
}

/// Update live solar elevation & cloud cover so canopy radiative conservation reflects real ephemeris.
pub fn update_solar_radiative_context(solar_elevation_deg: f64, cloud_cover_01: f32) {
    ETHOLOGY_STATE.with(|s| s.borrow_mut().wind.update_solar_context(solar_elevation_deg, cloud_cover_01));
}

/// Advance live GPU wind cohorts & 60 Hz `EthologyMobScheduler` from the RAF frame loop.
/// Returns `true` when the live `BiomeWindUniformGpu` should be flushed to `QualiaPortal`.
pub fn step_live_ethology_tick<F: Fn(f64, f64) -> f64>(
    dt_s: f64,
    visitor_xz: [f64; 2],
    visitor_vel_xz: [f64; 2],
    ground_fn: F,
) -> bool {
    ETHOLOGY_STATE.with(|s| {
        let mut st = s.borrow_mut();
        let wt = st.wind.step(dt_s as f32, None);
        st.world.step_frame(dt_s, visitor_xz, visitor_vel_xz, wt.gust_alert_active, ground_fn);
        st.wind.needs_gpu_upload()
    })
}

/// Set a wind gust override (m/s) for the `monaro_flora` N3Logic engine WITHOUT manually advancing
/// `Rational60HzClock` (`MAJOR #8`: ethology ticks MUST advance strictly via the live RAF loop!).
pub fn inject_wind_gust_mps(wind_mps: f32) -> EthologyTelemetrySnapshot {
    ETHOLOGY_STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.wind.override_wind_mps = Some(wind_mps.clamp(0.0, 35.0));
        let wt = st.wind.step(0.0, None);
        st.world.telemetry_snapshot(wt)
    })
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn publish_live_ethology_telemetry() -> EthologyTelemetrySnapshot {
    let snap = current_ethology_telemetry();
    if let Some(win) = web_sys::window() {
        if let Ok(raw) = serde_json::to_string(&snap) {
            if let Ok(parsed) = js_sys::JSON::parse(&raw) {
                let _ = js_sys::Reflect::set(&win, &"__webizenEthologyTelemetry".into(), &parsed);
            }
        }
    }
    snap
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn ensure_ethology_window_hooks(state: &crate::runtime::Shared) {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsValue;

    let _ = state;
    let should_install = ETHOLOGY_STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.hooks_installed { false } else { st.hooks_installed = true; true }
    });
    if !should_install {
        return;
    }
    let Some(win) = web_sys::window() else { return };
    let get_cb = Closure::<dyn FnMut() -> JsValue>::new(move || {
        let snap = publish_live_ethology_telemetry();
        serde_json::to_string(&snap)
            .ok()
            .and_then(|raw| js_sys::JSON::parse(&raw).ok())
            .unwrap_or(JsValue::NULL)
    });
    let _ = js_sys::Reflect::set(&win, &"__webizenGetEthologyTelemetry".into(), get_cb.as_ref());
    get_cb.forget();

    let gust_cb = Closure::<dyn FnMut(f64) -> JsValue>::new(move |mps: f64| {
        let spd = if mps.is_finite() { mps as f32 } else { 11.5 };
        let snap = inject_wind_gust_mps(spd);
        let _ = publish_live_ethology_telemetry();
        serde_json::to_string(&snap)
            .ok()
            .and_then(|raw| js_sys::JSON::parse(&raw).ok())
            .unwrap_or(JsValue::NULL)
    });
    let _ = js_sys::Reflect::set(&win, &"__webizenTriggerWindGust".into(), gust_cb.as_ref());
    gust_cb.forget();
    let _ = publish_live_ethology_telemetry();
}
