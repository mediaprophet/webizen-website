// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Live production `PlenumWorld` singleton and async `catchment-600m.m64` streamer (`WP-39`).

use super::clock::ScenarioBranch;
use super::earth_strata::FourStratumSample;
use super::floating_origin::WorldPos64;
use super::m64_decoder::decode_m64_height_and_hydrology;
use super::m64_types::DEFAULT_NATURAL_REGOLITH_SHEAR_KPA;
use super::world::PlenumWorld;

pub const CATCHMENT_600M_M64_CHUNK_ID: &str = "cotter-catchment-600m";
pub const CATCHMENT_600M_MIN_XZ: [f64; 2] = [-300.0, -300.0];
pub const CATCHMENT_600M_MAX_XZ: [f64; 2] = [300.0, 300.0];
pub const CATCHMENT_600M_PRIMARY_PATH: &str =
    "/intenteco/cotter-bend-terrain/dist/catchment-600m.m64";
pub const CATCHMENT_600M_VARIANT_PATH: &str =
    "/intenteco/cotter-bend-terrain/dist/variants/catchment-600m.m64";
/// Legacy re-export alias retained for API compatibility; resolves strictly via federated
/// `SignedMirrorDirectory` instead of hardcoded GitHub raw URLs (`REQ-DECENT-01`).
pub const CATCHMENT_600M_GITHUB_RAW_URL: &str = CATCHMENT_600M_PRIMARY_PATH;

struct LivePlenumSingleton {
    plenum: PlenumWorld,
    has_mounted_m64: bool,
}

impl Default for LivePlenumSingleton {
    fn default() -> Self {
        Self {
            plenum: PlenumWorld::new(WorldPos64::new(0.0, 0.0, 0.0)),
            has_mounted_m64: false,
        }
    }
}

thread_local! {
    static LIVE_PLENUM_WORLD: core::cell::RefCell<LivePlenumSingleton> =
        core::cell::RefCell::new(LivePlenumSingleton::default());
    static CATCHMENT_M64_STREAM_STARTED: core::cell::Cell<bool> =
        const { core::cell::Cell::new(false) };
}

#[cfg(test)]
pub(super) fn reset_live_plenum_for_test() {
    LIVE_PLENUM_WORLD.with(|c| {
        *c.borrow_mut() = LivePlenumSingleton::default();
    });
}

#[inline]
fn current_transaction_unix_s() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        let ms = js_sys::Date::now();
        if ms.is_finite() && ms > 0.0 {
            return (ms / 1000.0).round() as i64;
        }
    }
    1_798_000_000
}

/// Borrow the live production [`PlenumWorld`] singleton read-only (`WP-39`).
pub fn with_live_plenum_world<R>(f: impl FnOnce(&PlenumWorld) -> R) -> R {
    LIVE_PLENUM_WORLD.with(|cell| {
        let st = cell.borrow();
        f(&st.plenum)
    })
}

/// True once `catchment-600m.m64` (or another catchment `.m64` chunk) has mounted into `LIVE_PLENUM_WORLD`.
pub fn live_plenum_has_mounted_m64() -> bool {
    LIVE_PLENUM_WORLD.with(|cell| cell.borrow().has_mounted_m64)
}

/// Update `LIVE_PLENUM_WORLD`'s [`super::clock::BitemporalEarthClock`] from any legacy epoch token or calendar year (`1788..=2050`).
pub fn set_live_plenum_epoch(band_or_year: &str) {
    let tx_s = current_transaction_unix_s();
    LIVE_PLENUM_WORLD.with(|cell| {
        cell.borrow_mut().plenum.set_epoch_str(band_or_year, tx_s);
    });
}

/// Decode and mount `catchment-600m.m64` into `LIVE_PLENUM_WORLD` over `[-300.0, -300.0]..[300.0, 300.0]`.
pub fn mount_live_catchment_m64(bytes: &[u8]) -> Result<(), String> {
    let grid = decode_m64_height_and_hydrology(bytes)?;
    LIVE_PLENUM_WORLD.with(|cell| {
        let mut st = cell.borrow_mut();
        st.plenum.mount_decoded_m64(
            CATCHMENT_600M_M64_CHUNK_ID,
            CATCHMENT_600M_MIN_XZ,
            CATCHMENT_600M_MAX_XZ,
            grid,
        );
        st.has_mounted_m64 = true;
    });
    Ok(())
}

/// Sample `LIVE_PLENUM_WORLD` at `(x, z)` when `.m64` terrain is mounted (or when a non-2026
/// bitemporal epoch / earthwork rewind is active inside `[-300, 300]`).
pub fn sample_live_plenum_ground(x: f64, z: f64) -> Option<FourStratumSample> {
    if !x.is_finite() || !z.is_finite() {
        return None;
    }
    LIVE_PLENUM_WORLD.with(|cell| {
        let st = cell.borrow();
        if st.has_mounted_m64 && st.plenum.has_m64_coverage_at(x, z) {
            return Some(st.plenum.sample_four_strata(x, z));
        }
        let in_catchment = (-300.0..=300.0).contains(&x) && (-300.0..=300.0).contains(&z);
        let non_default_clock = (st.plenum.clock.valid_year - 2026.0).abs() > 1.0e-3
            || st.plenum.clock.scenario_branch != ScenarioBranch::EmpiricalBaseline;
        if in_catchment && (st.has_mounted_m64 || non_default_clock) {
            Some(st.plenum.sample_four_strata(x, z))
        } else {
            None
        }
    })
}

/// Evaluate the Four-Stratum Bitemporal Earth model at `(x, z)` using mounted `.m64` terrain when
/// resident, or applying reversible `1834..2050` road/pad earthwork rewinds directly atop `fallback_elev_m`.
pub fn sample_live_plenum_with_fallback(
    x: f64,
    z: f64,
    fallback_elev_m: f64,
) -> FourStratumSample {
    let safe_x = if x.is_finite() { x } else { 0.0 };
    let safe_z = if z.is_finite() { z } else { 0.0 };
    let safe_fb = if fallback_elev_m.is_finite() {
        fallback_elev_m
    } else {
        0.0
    };

    LIVE_PLENUM_WORLD.with(|cell| {
        let st = cell.borrow();
        if st.has_mounted_m64 && st.plenum.has_m64_coverage_at(safe_x, safe_z) {
            return st.plenum.sample_four_strata(safe_x, safe_z);
        }
        st.plenum.strata_evaluator.evaluate_at(
            safe_x,
            safe_z,
            &st.plenum.clock,
            safe_fb,
            0.0,
            [0.0, 0.0],
            DEFAULT_NATURAL_REGOLITH_SHEAR_KPA,
            true,
        )
    })
}

/// Once-guarded background fetch & mount of `catchment-600m.m64` into `LIVE_PLENUM_WORLD` (`WP-39`).
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub fn ensure_catchment_m64_streamed() {
    let already_done = CATCHMENT_M64_STREAM_STARTED.with(|f| {
        if f.get() {
            true
        } else {
            f.set(true);
            false
        }
    });
    if already_done || live_plenum_has_mounted_m64() {
        return;
    }

    wasm_bindgen_futures::spawn_local(async move {
        use wasm_bindgen::JsCast;
        const MAX_M64_BYTES: usize = 16 * 1024 * 1024;

        for logical_path in [CATCHMENT_600M_PRIMARY_PATH, CATCHMENT_600M_VARIANT_PATH] {
            if let Ok(raw) = super::super::bytes(logical_path, MAX_M64_BYTES).await {
                if mount_live_catchment_m64(&raw).is_ok() {
                    return;
                }
            }
        }

        if let Some(win) = web_sys::window() {
            let local_dev = crate::runtime::http_fetch::is_local_dev_host();
            let mut cands = crate::runtime::federation::resolve_federated_candidates(
                CATCHMENT_600M_PRIMARY_PATH,
                &[],
                true,
            );
            if local_dev {
                cands.retain(|(_, u)| u.starts_with('/'));
            }
            for (mirror_id, url) in cands {
                let Ok(resp_val) = wasm_bindgen_futures::JsFuture::from(win.fetch_with_str(&url)).await else {
                    crate::runtime::federation::mark_federated_mirror_degraded(&mirror_id);
                    continue;
                };
                let Ok(resp) = resp_val.dyn_into::<web_sys::Response>() else {
                    continue;
                };
                if !resp.ok() {
                    crate::runtime::federation::mark_federated_mirror_degraded(&mirror_id);
                    continue;
                }
                let Ok(ab_promise) = resp.array_buffer() else {
                    continue;
                };
                let Ok(ab) = wasm_bindgen_futures::JsFuture::from(ab_promise).await else {
                    continue;
                };
                let arr = js_sys::Uint8Array::new(&ab);
                if (arr.length() as usize) <= MAX_M64_BYTES
                    && mount_live_catchment_m64(&arr.to_vec()).is_ok()
                {
                    return;
                }
            }
        }
    });
}

/// Native / non-WASM no-op stub for [`ensure_catchment_m64_streamed`].
#[cfg(not(all(target_arch = "wasm32", feature = "qualia-runtime")))]
pub fn ensure_catchment_m64_streamed() {}
