// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Pure-Rust boot, frame timing, loading-curtain, worker-scope, and texture
//! admission predicates (`SOTA-03`). Compiled on both native test hosts and `wasm32`.

use etalon_wasm::TransportMode;

/// Maximum per-frame delta accepted by the simulation/portal loop (seconds).
pub const MAX_FRAME_DT_SECONDS: f32 = 0.1;

/// Daylight clear sky preset (`AtmospherePreset::from_id(1)` / `time-of-day.vibe` morning-midday).
pub const DAYLIGHT_SKY_PRESET_ID: u32 = 1;

/// Daylight clear RGB matching `AtmospherePreset::from_id(1)` (`#5c94dc`).
pub const DAYLIGHT_CLEAR_RGB: [f64; 3] = [0.36, 0.58, 0.86];

/// Daylight sun direction + radiance + ambient irradiance tuned for crisp directional shadows,
/// aerial perspective, and visibly sunlit clouds (`sky.wgsl` avoids pegging `fair_to_clear` at 1.0).
pub const DAYLIGHT_SUN_DEFAULT: [f32; 5] = [0.66, 0.56, 0.50, 1.28, 0.36];

/// Convert a raw `requestAnimationFrame` delta in milliseconds into clamped seconds (`<= 0.1 s`).
#[inline]
pub fn clamp_frame_dt_seconds(raw_interval_ms: f64) -> f32 {
    if !raw_interval_ms.is_finite() || raw_interval_ms <= 0.0 {
        return 0.0;
    }
    ((raw_interval_ms * 0.001) as f32).clamp(0.0, MAX_FRAME_DT_SECONDS)
}

/// Convert clamped seconds (`<= 0.1 s`) into the `dt_ms` unit expected by
/// `QualiaPortal::tick(canvas, dt_ms)` (which internally multiplies by `0.001`).
#[inline]
pub fn frame_dt_s_to_portal_ms(dt_s: f32) -> f32 {
    if !dt_s.is_finite() || dt_s <= 0.0 {
        return 0.0;
    }
    dt_s.clamp(0.0, MAX_FRAME_DT_SECONDS) * 1000.0
}

/// Loading-curtain dismissal predicate (`9e749ca` fix).
/// Refuses frame-count-only dismissal (e.g. frame 2 alone); requires terrain Ring 0,
/// core hero slots, authored sky/lighting, AND at least one lit painted frame.
#[inline]
pub fn should_dismiss_loading_curtain(
    terrain_ring0_ready: bool,
    core_hero_ready: bool,
    sky_lighting_ready: bool,
    lit_frames_painted: u64,
) -> bool {
    terrain_ring0_ready && core_hero_ready && sky_lighting_ready && lit_frames_painted >= 1
}

/// Confirmed runtime scope of the asset streaming pipeline (`RUNTIME-04`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerRuntimeStatus {
    Initializing,
    ConfirmedWorkerGlobalScope,
    FallbackMainThread,
    Unavailable,
}

/// Returns true only when a message explicitly confirms execution inside `WorkerGlobalScope`.
#[inline]
pub fn should_confirm_worker_scope(reported_scope: &str, in_worker_global_scope: bool) -> bool {
    in_worker_global_scope && reported_scope == "WorkerGlobalScope"
}

/// Emits `"Web Worker: active"` ONLY when confirmed inside a real `WorkerGlobalScope`.
#[inline]
pub fn worker_status_label(status: WorkerRuntimeStatus) -> &'static str {
    match status {
        WorkerRuntimeStatus::ConfirmedWorkerGlobalScope => "Web Worker: active",
        WorkerRuntimeStatus::FallbackMainThread => "Web Worker: fallback (main-thread)",
        WorkerRuntimeStatus::Unavailable => "Web Worker: unavailable",
        WorkerRuntimeStatus::Initializing => "Web Worker: initializing",
    }
}

/// Select `etalon_wasm::TransportMode` from `crossOriginIsolated` (COOP/COEP) state.
#[inline]
pub fn select_worker_transport(cross_origin_isolated: bool) -> TransportMode {
    if cross_origin_isolated {
        TransportMode::SharedArrayBufferRing
    } else {
        TransportMode::TransferableArrayBuffer
    }
}

/// Resolve exact texture URLs from `qhmc:OntologicalIndex` / `CartridgeAssetRegistry` entries.
/// Zero speculative HTTP 404 probing suffixes (`foliage-*`, `bark-*`, `sporocarp-*`, etc.).
pub fn select_exact_texture_urls(registered_urls: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for raw in registered_urls {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.contains("..")
            || trimmed.contains('\\')
            || trimmed.starts_with("//")
        {
            continue;
        }
        if !out.iter().any(|existing: &String| existing == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    out
}

/// Enforce `REQ-RENDER-05` fail-closed texture admission for approved textured `.10d` assets.
/// Rejects both `Ok(false)` (silent drop) and `Err(msg)` with an explicit diagnostic string.
pub fn check_fail_closed_texture_admission(
    texture_id: &str,
    upload_result: Result<bool, String>,
) -> Result<(), String> {
    match upload_result {
        Ok(true) => Ok(()),
        Ok(false) => Err(format!(
            "Texture admission refused (fail-closed): GPU upload returned false for {texture_id}"
        )),
        Err(reason) => Err(format!(
            "Texture admission failed (fail-closed) for {texture_id}: {reason}"
        )),
    }
}

/// Choose the live graphics backend label from boot receipt fields (`graphics_backend` then `renderer`).
pub fn resolve_live_backend<'a>(
    graphics_backend: Option<&'a str>,
    renderer: Option<&'a str>,
) -> Option<&'a str> {
    graphics_backend
        .filter(|s| !s.trim().is_empty())
        .or_else(|| renderer.filter(|s| !s.trim().is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curtain_refuses_frame_two_alone_and_requires_full_residency() {
        assert!(!should_dismiss_loading_curtain(false, false, false, 2));
        assert!(!should_dismiss_loading_curtain(true, false, true, 2));
        assert!(!should_dismiss_loading_curtain(true, true, false, 2));
        assert!(!should_dismiss_loading_curtain(false, true, true, 2));
        assert!(!should_dismiss_loading_curtain(true, true, true, 0));
        assert!(should_dismiss_loading_curtain(true, true, true, 1));
        assert!(should_dismiss_loading_curtain(true, true, true, 2));
    }

    #[test]
    fn dt_seconds_clamps_ms_to_seconds_and_caps_at_point_one() {
        assert!((clamp_frame_dt_seconds(16.0) - 0.016).abs() < 1e-6);
        assert!((clamp_frame_dt_seconds(500.0) - 0.1).abs() < 1e-6);
        assert_eq!(clamp_frame_dt_seconds(0.0), 0.0);
        assert_eq!(clamp_frame_dt_seconds(-10.0), 0.0);
        assert_eq!(clamp_frame_dt_seconds(f64::NAN), 0.0);
        assert!((frame_dt_s_to_portal_ms(0.016) - 16.0).abs() < 1e-4);
        assert!((frame_dt_s_to_portal_ms(0.5) - 100.0).abs() < 1e-4);
    }

    #[test]
    fn worker_active_label_requires_confirmed_worker_global_scope() {
        assert!(!should_confirm_worker_scope("main-thread", false));
        assert!(!should_confirm_worker_scope("main-thread", true));
        assert!(!should_confirm_worker_scope("WorkerGlobalScope", false));
        assert!(should_confirm_worker_scope("WorkerGlobalScope", true));

        assert_eq!(
            worker_status_label(WorkerRuntimeStatus::ConfirmedWorkerGlobalScope),
            "Web Worker: active"
        );
        assert_ne!(
            worker_status_label(WorkerRuntimeStatus::FallbackMainThread),
            "Web Worker: active"
        );
        assert_ne!(
            worker_status_label(WorkerRuntimeStatus::Unavailable),
            "Web Worker: active"
        );
        assert_ne!(
            worker_status_label(WorkerRuntimeStatus::Initializing),
            "Web Worker: active"
        );
        assert_eq!(
            select_worker_transport(true),
            TransportMode::SharedArrayBufferRing
        );
        assert_eq!(
            select_worker_transport(false),
            TransportMode::TransferableArrayBuffer
        );
    }

    #[test]
    fn exact_texture_lookup_rejects_traversal_and_deduplicates_without_speculative_probes() {
        let resolved = select_exact_texture_urls(vec![
            "/intenteco/gum/dist/exact-albedo.ktx2".into(),
            "/intenteco/gum/dist/exact-albedo.ktx2".into(),
            "/intenteco/../escape.png".into(),
            "//cdn.invalid/x.png".into(),
            "   ".into(),
        ]);
        assert_eq!(resolved, vec!["/intenteco/gum/dist/exact-albedo.ktx2"]);
        assert!(select_exact_texture_urls(Vec::new()).is_empty());
    }

    #[test]
    fn fail_closed_texture_admission_rejects_ok_false_and_err() {
        assert!(check_fail_closed_texture_admission("tex-a", Ok(true)).is_ok());
        let dropped = check_fail_closed_texture_admission("tex-a", Ok(false)).unwrap_err();
        assert!(dropped.contains("fail-closed") && dropped.contains("tex-a"));
        let failed =
            check_fail_closed_texture_admission("tex-b", Err("bad ktx2".into())).unwrap_err();
        assert!(failed.contains("fail-closed") && failed.contains("bad ktx2"));
    }

    #[test]
    fn live_backend_prefers_graphics_backend_and_falls_back_to_renderer() {
        assert_eq!(
            resolve_live_backend(Some("webgpu"), Some("webgl2")),
            Some("webgpu")
        );
        assert_eq!(resolve_live_backend(None, Some("webgl2")), Some("webgl2"));
        assert_eq!(resolve_live_backend(Some(""), Some("webgpu")), Some("webgpu"));
        assert_eq!(resolve_live_backend(None, None), None);
    }
}
