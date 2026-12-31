// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for WebGPU timeout bounds, fallback policy decisions, and boot phase telemetry.

use super::*;

#[test]
fn forced_webgl2_switch_triggers_only_on_explicit_webgl2_request() {
    assert!(should_force_webgl2("webgl2"));
    assert!(should_force_webgl2("WebGL2"));
    assert!(!should_force_webgl2("webgpu"));
    assert!(!should_force_webgl2("webgpu-or-webgl2"));
    assert!(should_force_webgl2(parse_requested_backend(
        "?backend=webgl2",
        None
    )));
    assert!(should_force_webgl2(parse_requested_backend(
        "?ewm=1",
        Some("webgl2")
    )));
    assert!(!should_force_webgl2(parse_requested_backend(
        "?backend=webgpu",
        Some("webgl2")
    )));
    assert!(!should_force_webgl2(parse_requested_backend("", None)));
}

#[test]
fn webgpu_timeout_defaults_and_clamps_within_bounds() {
    assert_eq!(default_webgpu_timeout_ms(), 8_000);
    assert_eq!(clamp_webgpu_timeout_ms(0), 500);
    assert_eq!(clamp_webgpu_timeout_ms(499), 500);
    assert_eq!(clamp_webgpu_timeout_ms(500), 500);
    assert_eq!(clamp_webgpu_timeout_ms(8_000), 8_000);
    assert_eq!(clamp_webgpu_timeout_ms(10_000), 10_000);
    assert_eq!(clamp_webgpu_timeout_ms(20_000), 10_000);
    assert_eq!(clamp_webgpu_timeout_ms(u32::MAX), 10_000);

    assert_eq!(parse_webgpu_timeout_ms(""), 8_000);
    assert_eq!(parse_webgpu_timeout_ms("?webgpu-timeout=250"), 500);
    assert_eq!(parse_webgpu_timeout_ms("?ewm=1&webgpu-timeout=4200"), 4_200);
    assert_eq!(parse_webgpu_timeout_ms("?webgpu-timeout=99999"), 10_000);
    assert_eq!(parse_webgpu_timeout_ms("?webgpu-timeout=invalid"), 8_000);

    assert_eq!(WEBGPU_INIT_COLD_BUDGET_MS, 45_000);
    assert_eq!(MAX_PORTAL_INIT_TIMEOUT_MS, 45_000);
    assert_eq!(clamp_portal_init_timeout_ms(45_000), 45_000);
    assert_eq!(clamp_portal_init_timeout_ms(60_000), 45_000);
    assert_eq!(remaining_init_timeout_ms(45_000, 1_500.0), 43_500);
    assert_eq!(remaining_init_timeout_ms(3_500, 120.0), 3_380);
    assert_eq!(remaining_init_timeout_ms(3_500, 3_400.0), 500);
    assert_eq!(remaining_init_timeout_ms(3_500, f64::NAN), 3_500);
}

#[test]
fn boot_fallback_policy_honours_forced_backend_overrides() {
    let default_policy = BootFallbackPolicy::from_query("", None);
    assert_eq!(default_policy.requested_backend, "webgpu-or-webgl2");
    assert_eq!(default_policy.webgpu_timeout_ms, 8_000);
    assert!(default_policy.should_probe_webgpu());
    assert!(default_policy.allow_webgl2_fallback);

    let webgl2_policy = BootFallbackPolicy::from_query("?backend=webgl2", None);
    assert_eq!(webgl2_policy.requested_backend, "webgl2");
    assert!(!webgl2_policy.should_probe_webgpu());
    assert!(webgl2_policy.allow_webgl2_fallback);
    assert_eq!(
        decide_fallback(&webgl2_policy, WebGpuProbeOutcome::AdapterReady),
        FallbackDecision::UseWebGl2 {
            reason: "forced-webgl2"
        }
    );

    let webgpu_policy =
        BootFallbackPolicy::from_query("?backend=webgpu&webgpu-timeout=2000", Some("webgl2"));
    assert_eq!(webgpu_policy.requested_backend, "webgpu");
    assert_eq!(webgpu_policy.webgpu_timeout_ms, 2_000);
    assert!(webgpu_policy.should_probe_webgpu());
    assert!(!webgpu_policy.allow_webgl2_fallback);
    assert_eq!(
        decide_fallback(&webgpu_policy, WebGpuProbeOutcome::AdapterReady),
        FallbackDecision::AttemptWebGpu
    );
    assert_eq!(
        decide_fallback(&webgpu_policy, WebGpuProbeOutcome::TimedOut),
        FallbackDecision::Refuse {
            reason: "webgpu-probe-timeout"
        }
    );
    assert_eq!(
        decide_fallback(&webgpu_policy, WebGpuProbeOutcome::ApiUnavailable),
        FallbackDecision::Refuse {
            reason: "navigator-gpu-unavailable"
        }
    );
}

#[test]
fn timeout_and_unavailable_probes_fall_back_immediately_to_webgl2_by_default() {
    let policy = BootFallbackPolicy::from_query("?ewm=1", None);
    assert_eq!(
        decide_fallback(&policy, WebGpuProbeOutcome::AdapterReady),
        FallbackDecision::AttemptWebGpu
    );
    assert_eq!(
        decide_fallback(&policy, WebGpuProbeOutcome::TimedOut),
        FallbackDecision::UseWebGl2 {
            reason: "webgpu-probe-timeout"
        }
    );
    assert_eq!(
        decide_fallback(&policy, WebGpuProbeOutcome::ApiUnavailable),
        FallbackDecision::UseWebGl2 {
            reason: "navigator-gpu-unavailable"
        }
    );
    assert_eq!(
        decide_fallback(&policy, WebGpuProbeOutcome::AdapterNull),
        FallbackDecision::UseWebGl2 {
            reason: "webgpu-adapter-null"
        }
    );
    assert_eq!(
        decide_fallback(&policy, WebGpuProbeOutcome::Rejected),
        FallbackDecision::UseWebGl2 {
            reason: "webgpu-adapter-rejected"
        }
    );
    assert_eq!(
        decide_fallback(&policy, WebGpuProbeOutcome::InitFailed),
        FallbackDecision::UseWebGl2 {
            reason: "webgpu-init-failed"
        }
    );
}

#[test]
fn phase_telemetry_formatting_matches_bridge_contract() {
    assert_eq!(normalize_boot_backend(Some("webgpu")), "webgpu");
    assert_eq!(normalize_boot_backend(Some("WebGL2")), "webgl2");
    assert_eq!(normalize_boot_backend(Some("other")), "fallback");
    assert_eq!(normalize_boot_backend(None), "fallback");

    let mut telemetry = BootPhasesTelemetry::new(100.0);
    telemetry.record_phase("graphics-init-start", 112.345, Some("timeout=3500ms"));
    telemetry.record_phase("webgpu-probe-timeout", 3612.5, Some("stall \"quoted\"\nline"));
    telemetry.set_backend(Some("webgl2"), Some(3500.126), Some("webgpu-probe-timeout"));
    telemetry.mark_first_frame(3890.0, Some("webgl2"));
    // Second call must preserve the original firstFrameMs.
    telemetry.mark_first_frame(9999.0, Some("webgl2"));

    assert_eq!(telemetry.selected_backend, "webgl2");
    assert_eq!(telemetry.webgpu_probe_ms, Some(3500.13));
    assert_eq!(
        telemetry.webgpu_fallback_reason.as_deref(),
        Some("webgpu-probe-timeout")
    );
    assert_eq!(telemetry.first_frame_ms, Some(3790.0));
    assert_eq!(telemetry.phases.len(), 3);

    let json = telemetry.to_json_string();
    assert!(json.contains("\"startedMs\":100"));
    assert!(json.contains("\"selectedBackend\":\"webgl2\""));
    assert!(json.contains("\"webgpuProbeMs\":3500.13"));
    assert!(json.contains("\"webgpuFallbackReason\":\"webgpu-probe-timeout\""));
    assert!(json.contains("\"firstFrameMs\":3790"));
    assert!(json.contains("\"name\":\"graphics-init-start\",\"ms\":12.35,\"note\":\"timeout=3500ms\""));
    assert!(json.contains("\"note\":\"stall \\\"quoted\\\"\\nline\""));
    assert!(json.contains("\"name\":\"first-frame\",\"ms\":3790,\"note\":\"webgl2\""));

    let no_note = BootPhaseRecord::new("  telemetry-ready  ", -5.0, Some("   "));
    assert_eq!(no_note.to_json_string(), "{\"name\":\"telemetry-ready\",\"ms\":0}");
}
