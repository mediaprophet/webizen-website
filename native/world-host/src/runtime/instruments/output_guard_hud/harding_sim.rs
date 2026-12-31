// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! OUT-05 ITU-R BT.1702 Harding `< 3.0 Hz` live `anvil_output_guard` readback telemetry.
//!
//! Replaces the historical synthetic `4x4` pixel simulator with genuine telemetry from
//! `world.receipt["anvil_output_guard"]["out05_harding"]` backed by the `16x16` GPU
//! framebuffer readback ring. When no live GPU readback frames have been evaluated,
//! reports an explicit [`HardingTelemetryState::AwaitingGpuReadback`] state rather than
//! fabricating pixel data or synthetic pass verdicts.

use super::inspector::read_active_host_snapshot;
use super::*;
use crate::runtime::anvil_output_guard::ITU_BT1702_HARDING_CEILING_HZ;

/// Typed state for `OUT-05` Harding `< 3.0 Hz` flash-guard telemetry.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum HardingTelemetryState {
    LiveReceipt {
        profile_label: String,
        readback_source: String,
        readback_grid_dim: u64,
        frames_submitted: u64,
        frames_evaluated: u64,
        total_frames: u64,
        clamped_frames: u64,
        observed_flash_hz: f64,
        projected_flash_hz: f64,
        max_flash_hz: f64,
        ceiling_hz: f64,
        transitions_in_window: u64,
        clamped_now: bool,
        luma_flash_clamped: bool,
        red_flash_clamped: bool,
        requested_luminance: f64,
        emitted_luminance: f64,
    },
    AwaitingGpuReadback {
        profile_label: String,
        max_flash_hz: f64,
        ceiling_hz: f64,
        reason: &'static str,
    },
}

pub(super) fn read_harding_telemetry(state: &Lab) -> HardingTelemetryState {
    let active = read_active_host_snapshot(state);
    let receipt = state
        .try_borrow()
        .ok()
        .and_then(|lab| lab.world.try_borrow().ok().map(|w| w.receipt.clone()))
        .unwrap_or(Value::Null);
    let guard = &receipt["anvil_output_guard"];
    let harding = &guard["out05_harding"];
    let ceiling_hz = harding["ceiling_hz"]
        .as_f64()
        .unwrap_or(f64::from(ITU_BT1702_HARDING_CEILING_HZ));
    let max_flash_hz = harding["max_flash_hz"]
        .as_f64()
        .unwrap_or(active.harding_max_hz);

    if !guard.is_object() || !harding.is_object() {
        return HardingTelemetryState::AwaitingGpuReadback {
            profile_label: active.profile_label,
            max_flash_hz,
            ceiling_hz,
            reason: "No live world.receipt[\"anvil_output_guard\"][\"out05_harding\"] frame snapshot yet.",
        };
    }

    let frames_submitted = harding["readback_frames_submitted"].as_u64().unwrap_or(0);
    let frames_evaluated = harding["readback_frames_evaluated"].as_u64().unwrap_or(0);
    let total_frames = harding["total_frames"].as_u64().unwrap_or(0);
    if total_frames == 0 && frames_evaluated == 0 {
        return HardingTelemetryState::AwaitingGpuReadback {
            profile_label: active.profile_label,
            max_flash_hz,
            ceiling_hz,
            reason: "Output guard is active, awaiting first 16x16 GPU framebuffer readback sample.",
        };
    }

    HardingTelemetryState::LiveReceipt {
        profile_label: active.profile_label,
        readback_source: harding["readback_source"]
            .as_str()
            .unwrap_or("unprimed")
            .to_string(),
        readback_grid_dim: harding["readback_grid_dim"].as_u64().unwrap_or(16),
        frames_submitted,
        frames_evaluated,
        total_frames,
        clamped_frames: harding["clamped_frames"].as_u64().unwrap_or(0),
        observed_flash_hz: harding["observed_flash_hz"].as_f64().unwrap_or(0.0),
        projected_flash_hz: harding["projected_flash_hz"].as_f64().unwrap_or(0.0),
        max_flash_hz,
        ceiling_hz,
        transitions_in_window: harding["transitions_in_window"].as_u64().unwrap_or(0),
        clamped_now: harding["clamped"].as_bool().unwrap_or(false),
        luma_flash_clamped: harding["luma_flash_clamped"].as_bool().unwrap_or(false),
        red_flash_clamped: harding["red_flash_clamped"].as_bool().unwrap_or(false),
        requested_luminance: harding["requested_luminance"].as_f64().unwrap_or(0.0),
        emitted_luminance: harding["emitted_luminance"].as_f64().unwrap_or(0.0),
    }
}

pub(super) fn publish_harding_telemetry(state: &Lab) -> Result<(), JsValue> {
    if state.borrow().busy {
        return Err(err("Finish or cancel the current operation first"));
    }
    let snapshot = read_harding_telemetry(state);
    let (receipt, summary_text, rows, status_msg) = match snapshot {
        HardingTelemetryState::AwaitingGpuReadback {
            profile_label,
            max_flash_hz,
            ceiling_hz,
            reason,
        } => {
            let receipt = json!({
                "schema": "webizen.output-guard-harding-telemetry/v2",
                "state": "AwaitingGpuReadback",
                "synthetic_pixels_used": false,
                "hw_profile": profile_label,
                "guard_max_flash_hz": max_flash_hz,
                "ceiling_hz": ceiling_hz,
                "harding_safe": Value::Null,
                "reason": reason,
            });
            let summary = format!(
                "OUT-05 AwaitingGpuReadback ({profile_label}): {reason} Guard cap {:.2} Hz (< {:.2} Hz ceiling).",
                max_flash_hz, ceiling_hz
            );
            let rows = vec![
                vec!["Telemetry state".into(), "AwaitingGpuReadback".into()],
                vec!["Active Anvil profile".into(), profile_label],
                vec!["Configured flash cap / ceiling".into(), format!("{max_flash_hz:.2} Hz / < {ceiling_hz:.2} Hz")],
                vec!["Synthetic pixel fallback".into(), "Removed (zero fake 4x4 strobe data)".into()],
                vec!["Detail".into(), reason.into()],
            ];
            (
                receipt,
                summary,
                rows,
                "OUT-05 is awaiting live GPU framebuffer readback (no synthetic pixels emitted).",
            )
        }
        HardingTelemetryState::LiveReceipt {
            profile_label,
            readback_source,
            readback_grid_dim,
            frames_submitted,
            frames_evaluated,
            total_frames,
            clamped_frames,
            observed_flash_hz,
            projected_flash_hz,
            max_flash_hz,
            ceiling_hz,
            transitions_in_window,
            clamped_now,
            luma_flash_clamped,
            red_flash_clamped,
            requested_luminance,
            emitted_luminance,
        } => {
            let safe = observed_flash_hz < ceiling_hz;
            let receipt = json!({
                "schema": "webizen.output-guard-harding-telemetry/v2",
                "state": "LiveReceipt",
                "synthetic_pixels_used": false,
                "hw_profile": profile_label,
                "readback_source": readback_source,
                "readback_grid_dim": readback_grid_dim,
                "readback_frames_submitted": frames_submitted,
                "readback_frames_evaluated": frames_evaluated,
                "total_frames": total_frames,
                "clamped_frames": clamped_frames,
                "observed_flash_hz": observed_flash_hz,
                "projected_flash_hz": projected_flash_hz,
                "guard_max_flash_hz": max_flash_hz,
                "ceiling_hz": ceiling_hz,
                "transitions_in_window": transitions_in_window,
                "clamped_now": clamped_now,
                "luma_flash_clamped": luma_flash_clamped,
                "red_flash_clamped": red_flash_clamped,
                "requested_luminance": requested_luminance,
                "emitted_luminance": emitted_luminance,
                "harding_safe": safe,
            });
            let summary = format!(
                "OUT-05 live readback ({profile_label}, {readback_source} {readback_grid_dim}x{readback_grid_dim}): {observed_flash_hz:.2} Hz (< {ceiling_hz:.2} Hz: {}); {clamped_frames}/{total_frames} frames clamped.",
                if safe { "PASS" } else { "FAIL" }
            );
            let rows = vec![
                vec!["Telemetry state".into(), "LiveReceipt (real anvil_output_guard)".into()],
                vec!["Readback source / grid".into(), format!("{readback_source} ({readback_grid_dim}x{readback_grid_dim})")],
                vec!["Observed / projected flash rate".into(), format!("{observed_flash_hz:.2} Hz / {projected_flash_hz:.2} Hz (cap {max_flash_hz:.2} Hz, ceiling < {ceiling_hz:.2} Hz)")],
                vec!["Readback frames submitted / evaluated".into(), format!("{frames_submitted} / {frames_evaluated}")],
                vec!["Clamped / total frames".into(), format!("{clamped_frames} / {total_frames} (now: {clamped_now}, luma: {luma_flash_clamped}, red: {red_flash_clamped})")],
                vec!["Window transitions".into(), transitions_in_window.to_string()],
                vec!["Luminance (requested -> emitted)".into(), format!("{requested_luminance:.4} -> {emitted_luminance:.4}")],
            ];
            (
                receipt,
                summary,
                rows,
                "OUT-05 live anvil_output_guard telemetry snapshot published.",
            )
        }
    };

    publish(state, receipt.clone(), &summary_text)?;
    if let Some(box_el) = doc().get_element_by_id("native-output-harding-summary") {
        box_el.set_text_content(None);
        add(&box_el, "p", "", &summary_text)?;
        table(&box_el, &["Harding telemetry metric", "Observed value"], &rows)?;
    }
    let results = doc()
        .get_element_by_id("native-lab-results")
        .ok_or(err("Missing lab results"))?;
    table(&results, &["Harding telemetry metric", "Observed value"], &rows)?;
    evidence(&results, &receipt)?;
    text("native-lab-status", status_msg);
    Ok(())
}
