//! Platform-neutral `:4242` native discovery, pairing, and fallback protocol module.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use crate::native_accelerator::{
    select_accelerator, AcceleratorBackend, AcceleratorProbeInput, AcceleratorSelectionPlan,
    HostOsTarget,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[cfg(not(target_arch = "wasm32"))]
#[path = "port_4242_native_client.rs"]
pub mod native_client;

pub const DEFAULT_DAEMON_BASE_URL: &str = "http://127.0.0.1:4242";
pub const HEALTH_ENDPOINT: &str = "/health";
pub const QDNF_STATUS_ENDPOINT: &str = "/qdnf/status";
pub const QDNF_PAIR_SESSION_ENDPOINT: &str = "/qdnf/pair-session";
pub const QUERY_ENDPOINT: &str = "/query";
pub const EVAL_ENDPOINT: &str = "/eval";
pub const SCENE_HANDOFF_ENDPOINT: &str = "/api/v1/webizen/rpc";
pub const DEFAULT_TIMEOUT_MS: u64 = 1200;
pub const DEFAULT_RETRIES: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BridgeExecutionMode {
    NativeConnected,
    NativeDirect,
    StandaloneWasmFallback,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeterSlotSnapshot {
    #[serde(default)]
    pub milli_units: Option<u64>,
    #[serde(default = "default_unknown_quality")]
    pub quality: String,
}

fn default_unknown_quality() -> String {
    "unknown".into()
}

impl Default for MeterSlotSnapshot {
    fn default() -> Self {
        Self {
            milli_units: None,
            quality: default_unknown_quality(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FiveMeterTelemetry {
    #[serde(default)]
    pub energy_joules: MeterSlotSnapshot,
    #[serde(default)]
    pub time_seconds: MeterSlotSnapshot,
    #[serde(default)]
    pub typed_compute: MeterSlotSnapshot,
    #[serde(default)]
    pub byte_time: MeterSlotSnapshot,
    #[serde(default)]
    pub net_bytes: MeterSlotSnapshot,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DaemonHealthSnapshot {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub engine: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub dev_mode: bool,
    #[serde(default)]
    pub graph_quin_count: u64,
    #[serde(default)]
    pub graph_revision: u64,
    #[serde(default)]
    pub qdnf_active: bool,
    #[serde(default)]
    pub meters_active: bool,
    #[serde(default)]
    pub permissive_commons_sentinel_active: bool,
    #[serde(default)]
    pub anvil_backend: Option<String>,
    #[serde(default)]
    pub compute_lane: Option<String>,
    #[serde(default)]
    pub execution_environment: Value,
}

impl DaemonHealthSnapshot {
    pub fn is_online(&self) -> bool {
        matches!(
            self.status.trim().to_ascii_lowercase().as_str(),
            "active" | "ok" | "healthy"
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QdnfStatusSnapshot {
    #[serde(default)]
    pub qdnf_active: bool,
    #[serde(default)]
    pub meters_active: bool,
    #[serde(default)]
    pub permissive_commons_sentinel_active: bool,
    #[serde(default)]
    pub permissive_lane: Option<String>,
    #[serde(default)]
    pub peer_count: u32,
    #[serde(default)]
    pub active_backend: Option<String>,
    #[serde(default)]
    pub compute_lane: Option<String>,
    #[serde(default)]
    pub meters: Option<FiveMeterTelemetry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairSessionRequest {
    pub origin: String,
    pub client_id: String,
    pub requested_capabilities: Vec<String>,
    pub nonce: String,
}

impl PairSessionRequest {
    pub fn for_webizen(
        origin: impl Into<String>,
        client_id: impl Into<String>,
        nonce: impl Into<String>,
    ) -> Self {
        Self {
            origin: origin.into(),
            client_id: client_id.into(),
            requested_capabilities: vec![
                "qdnf".into(),
                "q42-query".into(),
                "vibe-eval".into(),
                "scene-handoff".into(),
                "meters".into(),
            ],
            nonce: nonce.into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairSessionResponse {
    #[serde(default)]
    pub paired: bool,
    #[serde(default)]
    pub session_token: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub active_backend: Option<String>,
    #[serde(default)]
    pub compute_lane: Option<String>,
    #[serde(default)]
    pub qdnf_active: bool,
    #[serde(default)]
    pub meters_active: bool,
    #[serde(default)]
    pub permissive_lane: Option<String>,
    #[serde(default)]
    pub meters: Option<FiveMeterTelemetry>,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BridgeSessionState {
    pub base_url: String,
    pub execution_mode: BridgeExecutionMode,
    pub wasm_fallback_active: bool,
    pub paired: bool,
    pub session_token: Option<String>,
    pub accelerator: AcceleratorSelectionPlan,
    pub health: Option<DaemonHealthSnapshot>,
    pub qdnf_status: Option<QdnfStatusSnapshot>,
    pub meters: FiveMeterTelemetry,
    pub fallback_reason: Option<String>,
}

pub fn validate_loopback_base_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    let rest = trimmed
        .strip_prefix("http://")
        .ok_or_else(|| "Loopback bridge requires http://127.0.0.1:<port> or http://localhost:<port>".to_string())?;
    if rest.contains('/') || rest.contains('@') || rest.contains('?') || rest.contains('#') {
        return Err("Loopback base URL must not contain paths, queries, or credentials".into());
    }
    let (host, port_str) = rest
        .rsplit_once(':')
        .ok_or_else(|| "Loopback base URL must specify an explicit TCP port".to_string())?;
    if !host.eq_ignore_ascii_case("127.0.0.1") && !host.eq_ignore_ascii_case("localhost") {
        return Err("Refusing non-loopback native bridge host".into());
    }
    let port: u16 = port_str
        .parse()
        .ok()
        .filter(|p| *p > 0)
        .ok_or_else(|| "Invalid loopback bridge TCP port".to_string())?;
    let canonical_host = if host.eq_ignore_ascii_case("localhost") {
        "localhost"
    } else {
        "127.0.0.1"
    };
    Ok(format!("http://{canonical_host}:{port}"))
}

pub fn reconcile_discovery(
    base_url: &str,
    health: Option<DaemonHealthSnapshot>,
    qdnf_status: Option<QdnfStatusSnapshot>,
    pair: Option<PairSessionResponse>,
    probe_input: &AcceleratorProbeInput,
    fallback_reason: Option<String>,
) -> BridgeSessionState {
    let health_ok = health.as_ref().is_some_and(DaemonHealthSnapshot::is_online);
    let paired_ok = health_ok && pair.as_ref().is_some_and(|p| p.paired);
    let backend_token = pair
        .as_ref()
        .and_then(|p| p.active_backend.as_deref())
        .or_else(|| qdnf_status.as_ref().and_then(|q| q.active_backend.as_deref()))
        .or_else(|| health.as_ref().and_then(|h| h.anvil_backend.as_deref()));
    let lane_token = pair
        .as_ref()
        .and_then(|p| p.compute_lane.as_deref())
        .or_else(|| qdnf_status.as_ref().and_then(|q| q.compute_lane.as_deref()))
        .or_else(|| health.as_ref().and_then(|h| h.compute_lane.as_deref()));

    let mut effective_input = probe_input.clone();
    effective_input.paired_4242_online = paired_ok;
    effective_input.paired_4242_backend = backend_token.and_then(AcceleratorBackend::from_token);
    effective_input.paired_4242_compute_lane = lane_token.and_then(AcceleratorBackend::from_token);

    let accelerator = select_accelerator(&effective_input);
    let meters = pair
        .as_ref()
        .and_then(|p| p.meters.clone())
        .or_else(|| qdnf_status.as_ref().and_then(|q| q.meters.clone()))
        .unwrap_or_default();

    if paired_ok {
        BridgeSessionState {
            base_url: base_url.to_string(),
            execution_mode: BridgeExecutionMode::NativeConnected,
            wasm_fallback_active: false,
            paired: true,
            session_token: pair.and_then(|p| p.session_token),
            accelerator,
            health,
            qdnf_status,
            meters,
            fallback_reason: None,
        }
    } else {
        let mode = if probe_input.os == HostOsTarget::WebAssembly {
            BridgeExecutionMode::StandaloneWasmFallback
        } else {
            BridgeExecutionMode::NativeDirect
        };
        let reason = fallback_reason.or_else(|| {
            pair.as_ref()
                .and_then(|p| p.reason.clone())
                .or_else(|| Some("local-4242-unreachable-or-unpaired".into()))
        });
        BridgeSessionState {
            base_url: base_url.to_string(),
            execution_mode: mode,
            wasm_fallback_active: accelerator.wasm_active,
            paired: false,
            session_token: None,
            accelerator,
            health,
            qdnf_status,
            meters,
            fallback_reason: reason,
        }
    }
}

#[cfg(test)]
#[path = "port_4242_bridge_tests.rs"]
mod tests;
