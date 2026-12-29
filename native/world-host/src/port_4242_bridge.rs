// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Platform-neutral `:4242` native discovery, pairing, and fallback protocol module.

use crate::native_accelerator::{
    select_accelerator, AcceleratorBackend, AcceleratorProbeInput, AcceleratorSelectionPlan,
    HostOsTarget,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[path = "port_4242_handshake.rs"]
pub mod handshake;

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
    let pair_token = pair
        .as_ref()
        .filter(|p| p.paired)
        .and_then(|p| p.session_token.as_deref())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string);
    let pair_missing_token = health_ok
        && pair.as_ref().is_some_and(|p| p.paired)
        && pair_token.is_none();
    let paired_ok = health_ok && pair_token.is_some();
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
            session_token: pair_token,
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
                .or_else(|| {
                    if pair_missing_token {
                        Some("missing-or-empty-pair-session-token".into())
                    } else {
                        Some("local-4242-unreachable-or-unpaired".into())
                    }
                })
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

/// Sanctuary Staging Quarantine IRI (`collect != activate`).
pub const SANCTUARY_STAGING_COLLECTION_IRI: &str = "sanctuary://qap/staging/collected";
/// Personal Sanctuary bitemporal Construct graph overlay IRI.
pub const SANCTUARY_CONSTRUCT_OVERLAY_IRI: &str = "sanctuary://construct/overlay";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SanctuaryManifoldState {
    /// Discovered via website or peer link and placed in quarantine (`collect != activate`).
    CollectedQuarantined,
    /// Cryptographic SHA-256 / QECP and SHACL policy checks passed; still awaiting user consent.
    PolicyVerified,
    /// Explicit natural-person consent granted; permitted to mount into Construct runtime.
    ActivatedConsented,
    /// Superseded historical snapshot pruned from 42 MiB hot runtime into `.qar` cold archive.
    ArchivedSupersededQar,
}

/// Bitemporal 4-timestamp record matching `.qar` (`QAR\0` v1) evidentiary archive semantics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QarBitemporalTimestamps {
    pub original_created_at_unix: i64,
    pub original_modified_at_unix: i64,
    pub sanctuary_ingested_at_unix: i64,
    pub archived_superseded_at_unix: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedManifoldEntry {
    pub manifold_iri: String,
    pub q42_url: String,
    pub sha256: String,
    pub state: SanctuaryManifoldState,
    pub policy_passed: bool,
    pub user_consented: bool,
    pub timestamps: QarBitemporalTimestamps,
}

/// Enforces the Sanctuary Staging Quarantine invariant (`collect != activate` in
/// `sanctuary://qap/staging/collected`) across standalone WASM, Chora, and `:4242` native modes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SanctuaryQuarantineLedger {
    entries: std::collections::BTreeMap<String, StagedManifoldEntry>,
}

impl SanctuaryQuarantineLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stage a discovered manifold descriptor into quarantine without activating or mounting it.
    pub fn collect_into_quarantine(
        &mut self,
        manifold_iri: impl Into<String>,
        q42_url: impl Into<String>,
        sha256: impl Into<String>,
        created_unix: i64,
        ingested_unix: i64,
    ) -> &StagedManifoldEntry {
        let iri = manifold_iri.into();
        let entry = StagedManifoldEntry {
            manifold_iri: iri.clone(),
            q42_url: q42_url.into(),
            sha256: sha256.into(),
            state: SanctuaryManifoldState::CollectedQuarantined,
            policy_passed: false,
            user_consented: false,
            timestamps: QarBitemporalTimestamps {
                original_created_at_unix: created_unix,
                original_modified_at_unix: created_unix,
                sanctuary_ingested_at_unix: ingested_unix,
                archived_superseded_at_unix: None,
            },
        };
        self.entries.insert(iri.clone(), entry);
        self.entries.get(&iri).expect("inserted entry")
    }

    pub fn record_policy_verification(&mut self, manifold_iri: &str, passed: bool) -> Result<(), String> {
        let entry = self
            .entries
            .get_mut(manifold_iri)
            .ok_or_else(|| format!("Unknown staged manifold: {manifold_iri}"))?;
        entry.policy_passed = passed;
        if passed && entry.state == SanctuaryManifoldState::CollectedQuarantined {
            entry.state = SanctuaryManifoldState::PolicyVerified;
        }
        Ok(())
    }

    /// Activate a staged manifold strictly iff both policy verification and explicit natural-person
    /// user consent have been granted (`collect != activate`).
    pub fn activate_with_user_consent(&mut self, manifold_iri: &str) -> Result<(), String> {
        let entry = self
            .entries
            .get_mut(manifold_iri)
            .ok_or_else(|| format!("Unknown staged manifold: {manifold_iri}"))?;
        if !entry.policy_passed {
            return Err("Refusing manifold activation before SHACL/QECP policy verification".into());
        }
        if entry.state == SanctuaryManifoldState::ArchivedSupersededQar {
            return Err("Superseded .qar archive entry cannot be directly activated".into());
        }
        entry.user_consented = true;
        entry.state = SanctuaryManifoldState::ActivatedConsented;
        Ok(())
    }

    pub fn is_activated(&self, manifold_iri: &str) -> bool {
        self.entries.get(manifold_iri).is_some_and(|e| {
            e.policy_passed
                && e.user_consented
                && e.state == SanctuaryManifoldState::ActivatedConsented
        })
    }

    pub fn archive_superseded_to_qar(
        &mut self,
        manifold_iri: &str,
        superseded_unix: i64,
    ) -> Result<QarBitemporalTimestamps, String> {
        let entry = self
            .entries
            .get_mut(manifold_iri)
            .ok_or_else(|| format!("Unknown staged manifold: {manifold_iri}"))?;
        entry.state = SanctuaryManifoldState::ArchivedSupersededQar;
        entry.timestamps.archived_superseded_at_unix = Some(superseded_unix);
        Ok(entry.timestamps)
    }

    pub fn public_status_json(&self, execution_mode: BridgeExecutionMode) -> Value {
        serde_json::json!({
            "staging_collection_iri": SANCTUARY_STAGING_COLLECTION_IRI,
            "overlay_iri": SANCTUARY_CONSTRUCT_OVERLAY_IRI,
            "collect_implies_activate": false,
            "execution_mode": execution_mode,
            "local_daemon_base_url": DEFAULT_DAEMON_BASE_URL,
            "local_fallback_store": "LocalFieldJournal",
            "cold_archive_container": "QAR\\0 v1",
            "staged_count": self.entries.len(),
        })
    }
}

#[cfg(test)]
#[path = "port_4242_bridge_tests.rs"]
mod tests;
