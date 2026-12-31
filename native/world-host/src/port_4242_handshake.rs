// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Mock-free `:4242` capability discovery, strict handshake validation, and Decision #9
//! native backend ordering. Live compute offload stays gated off until Phase R4-B.

use crate::native_accelerator::{AcceleratorBackend, HostOsTarget};
use crate::port_4242_bridge::{DaemonHealthSnapshot, PairSessionResponse, QdnfStatusSnapshot};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const HANDSHAKE_PROTOCOL_VERSION: u16 = 1;
pub const OFFLOAD_PHASE_R4_FLAG: &str = "compute-offload-r4";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandshakeRequest {
    pub protocol_version: u16,
    pub client_id: String,
    pub nonce: String,
    #[serde(default)]
    pub requested_offload_flag: Option<String>,
}

impl HandshakeRequest {
    pub fn new(client_id: impl Into<String>, nonce: impl Into<String>) -> Self {
        Self {
            protocol_version: HANDSHAKE_PROTOCOL_VERSION,
            client_id: client_id.into(),
            nonce: nonce.into(),
            requested_offload_flag: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostCapabilityAdvertisement {
    pub protocol_version: u16,
    pub daemon_version: String,
    pub os_target: HostOsTarget,
    pub backends: Vec<AcceleratorBackend>,
    pub supports_qmsh_v2: bool,
    pub supports_cuda_interop: bool,
    pub supports_metal_shared_mem: bool,
    pub supports_dx12_work_graphs: bool,
    pub live_compute_offload_ready: bool,
    pub nonce_echo: String,
    #[serde(default)]
    pub session_token_sha256: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HandshakeRejectReason {
    DaemonOffline,
    ProtocolVersionMismatch { expected: u16, actual: u16 },
    EmptyNonce,
    NonceMismatch,
    EmptyDaemonVersion,
    EmptyBackends,
    InvalidBackendToken(String),
    FakeOrStubBackend(String),
    NonHardwareBackendInAdvertisement(AcceleratorBackend),
    InvalidSessionTokenDigest,
    ExecutionEnvironmentMismatch,
}

impl core::fmt::Display for HandshakeRejectReason {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { write!(f, "{self:?}") }
}

impl std::error::Error for HandshakeRejectReason {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedHostSession {
    pub protocol_version: u16,
    pub daemon_version: String,
    pub os_target: HostOsTarget,
    pub preferred_backend: AcceleratorBackend,
    pub paired_compute_lane: Option<AcceleratorBackend>,
    pub backends: Vec<AcceleratorBackend>,
    pub supports_qmsh_v2: bool,
    pub supports_cuda_interop: bool,
    pub supports_metal_shared_mem: bool,
    pub supports_dx12_work_graphs: bool,
    /// Explicitly forced `false` in Phase R2 (Decision #9); activation waits for Phase R4-B.
    pub live_compute_offload_active: bool,
    pub offload_deferred_to_r4: bool,
    pub session_token_sha256: Option<String>,
    pub lane_rationale: String,
}

/// Computes lowercase hex SHA-256 of a paired session token without retaining the secret.
pub fn digest_session_token_sha256(token: &str) -> String {
    let bytes = Sha256::digest(token.as_bytes());
    let mut out = String::with_capacity(64);
    for b in bytes {
        use core::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() { return false; }
    a.iter().zip(b.iter()).fold(0u8, |acc, (&x, &y)| acc | (x ^ y)) == 0
}

fn is_lower_hex_sha256(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_fake_backend_token(token: &str) -> bool {
    let lower = token.trim().to_ascii_lowercase();
    matches!(lower.as_str(), "mock" | "stub" | "fake" | "dummy" | "simulated" | "placeholder" | "noop" | "null")
        || lower.starts_with("mock-") || lower.starts_with("stub-") || lower.starts_with("fake-")
}

fn parse_os_target(token: &str) -> Option<HostOsTarget> {
    match token.trim().to_ascii_lowercase().as_str() {
        "macos" | "darwin" => Some(HostOsTarget::MacOs),
        "ios" => Some(HostOsTarget::Ios),
        "windows" | "win32" => Some(HostOsTarget::Windows),
        "linux" => Some(HostOsTarget::Linux),
        "android" => Some(HostOsTarget::Android),
        "wasm32" | "wasm" | "webassembly" => Some(HostOsTarget::WebAssembly),
        _ => None,
    }
}

fn parse_strict_backend(token: &str) -> Result<AcceleratorBackend, HandshakeRejectReason> {
    if is_fake_backend_token(token) {
        return Err(HandshakeRejectReason::FakeOrStubBackend(token.to_string()));
    }
    let backend = AcceleratorBackend::from_token(token)
        .ok_or_else(|| HandshakeRejectReason::InvalidBackendToken(token.to_string()))?;
    if matches!(backend, AcceleratorBackend::WasmWebGpu | AcceleratorBackend::WasmWebGl2) {
        return Err(HandshakeRejectReason::NonHardwareBackendInAdvertisement(backend));
    }
    Ok(backend)
}

fn push_unique(list: &mut Vec<AcceleratorBackend>, backend: AcceleratorBackend) {
    if !list.contains(&backend) { list.push(backend); }
}

/// Selects the native lane strictly following Decision #9:
/// `Vulkan + CUDA` -> `Metal` -> `DX12` -> `Vulkan` -> hardware fallback.
/// Rejects browser backends and `CpuFallback`-only advertisements.
pub fn select_preferred_native_lane(
    backends: &[AcceleratorBackend],
    supports_cuda_interop: bool,
) -> Result<(AcceleratorBackend, Option<AcceleratorBackend>, String), HandshakeRejectReason> {
    if backends.is_empty() { return Err(HandshakeRejectReason::EmptyBackends); }
    for &b in backends {
        if matches!(b, AcceleratorBackend::WasmWebGpu | AcceleratorBackend::WasmWebGl2) {
            return Err(HandshakeRejectReason::NonHardwareBackendInAdvertisement(b));
        }
    }
    let hardware: Vec<AcceleratorBackend> =
        backends.iter().copied().filter(|b| b.is_native_hardware()).collect();
    if hardware.is_empty() {
        return Err(HandshakeRejectReason::NonHardwareBackendInAdvertisement(
            AcceleratorBackend::CpuFallback,
        ));
    }
    let has_vulkan = hardware.contains(&AcceleratorBackend::Vulkan);
    let has_cuda = hardware.contains(&AcceleratorBackend::Cuda) || supports_cuda_interop;
    if has_vulkan && has_cuda {
        return Ok((AcceleratorBackend::Vulkan, Some(AcceleratorBackend::Cuda), "decision-9:vulkan+cuda".into()));
    }
    if hardware.contains(&AcceleratorBackend::Metal) {
        return Ok((AcceleratorBackend::Metal, None, "decision-9:metal".into()));
    }
    if hardware.contains(&AcceleratorBackend::Dx12) {
        return Ok((AcceleratorBackend::Dx12, None, "decision-9:dx12".into()));
    }
    if has_vulkan {
        return Ok((AcceleratorBackend::Vulkan, None, "decision-9:vulkan".into()));
    }
    let fallback = hardware[0];
    let lane = (fallback == AcceleratorBackend::Cuda).then_some(AcceleratorBackend::Cuda);
    Ok((fallback, lane, format!("decision-9:fallback:{}", fallback.as_str())))
}

/// Fail-closed validation of a `:4242` host capability advertisement against `req`.
/// Decision #9: `live_compute_offload_active` is strictly `false` during Phase R2.
pub fn validate_handshake_response(
    req: &HandshakeRequest,
    adv: &HostCapabilityAdvertisement,
) -> Result<VerifiedHostSession, HandshakeRejectReason> {
    if req.nonce.trim().is_empty() { return Err(HandshakeRejectReason::EmptyNonce); }
    if adv.protocol_version != req.protocol_version {
        return Err(HandshakeRejectReason::ProtocolVersionMismatch {
            expected: req.protocol_version,
            actual: adv.protocol_version,
        });
    }
    if adv.nonce_echo.trim().is_empty() || !constant_time_eq(adv.nonce_echo.as_bytes(), req.nonce.as_bytes()) {
        return Err(HandshakeRejectReason::NonceMismatch);
    }
    if adv.daemon_version.trim().is_empty() { return Err(HandshakeRejectReason::EmptyDaemonVersion); }
    if adv.backends.is_empty() { return Err(HandshakeRejectReason::EmptyBackends); }
    for &b in &adv.backends {
        if matches!(b, AcceleratorBackend::WasmWebGpu | AcceleratorBackend::WasmWebGl2) {
            return Err(HandshakeRejectReason::NonHardwareBackendInAdvertisement(b));
        }
    }
    if !adv.backends.iter().any(|b| b.is_native_hardware()) {
        return Err(HandshakeRejectReason::NonHardwareBackendInAdvertisement(adv.backends[0]));
    }
    let Some(ref digest) = adv.session_token_sha256 else {
        return Err(HandshakeRejectReason::InvalidSessionTokenDigest);
    };
    if !is_lower_hex_sha256(digest) { return Err(HandshakeRejectReason::InvalidSessionTokenDigest); }
    let (preferred_backend, paired_compute_lane, lane_rationale) =
        select_preferred_native_lane(&adv.backends, adv.supports_cuda_interop)?;
    Ok(VerifiedHostSession {
        protocol_version: adv.protocol_version,
        daemon_version: adv.daemon_version.clone(),
        os_target: adv.os_target,
        preferred_backend,
        paired_compute_lane,
        backends: adv.backends.clone(),
        supports_qmsh_v2: adv.supports_qmsh_v2,
        supports_cuda_interop: adv.supports_cuda_interop,
        supports_metal_shared_mem: adv.supports_metal_shared_mem,
        supports_dx12_work_graphs: adv.supports_dx12_work_graphs,
        live_compute_offload_active: false,
        offload_deferred_to_r4: adv.live_compute_offload_ready,
        session_token_sha256: Some(digest.clone()),
        lane_rationale,
    })
}

/// Derives a [`HostCapabilityAdvertisement`] strictly from real `:4242` `/health` and
/// `/qdnf/status` snapshots without synthetic defaults, fabricated nonces, or unauthenticated
/// session tokens. Callers must bind a paired token via [`attach_pair_token_digest`].
pub fn parse_handshake_from_health(
    health: &DaemonHealthSnapshot,
    qdnf: &QdnfStatusSnapshot,
    req_nonce: &str,
) -> Result<HostCapabilityAdvertisement, HandshakeRejectReason> {
    if !health.is_online() { return Err(HandshakeRejectReason::DaemonOffline); }
    if req_nonce.trim().is_empty() { return Err(HandshakeRejectReason::EmptyNonce); }
    if health.version.trim().is_empty() { return Err(HandshakeRejectReason::EmptyDaemonVersion); }
    let env = &health.execution_environment;
    let protocol_version = env.get("protocol_version")
        .and_then(|v| v.as_u64())
        .and_then(|n| u16::try_from(n).ok())
        .ok_or(HandshakeRejectReason::ExecutionEnvironmentMismatch)?;
    let os_target = env.get("os_target")
        .and_then(|v| v.as_str())
        .and_then(parse_os_target)
        .ok_or(HandshakeRejectReason::ExecutionEnvironmentMismatch)?;
    let mut backends = Vec::new();
    if let Some(arr) = env.get("backends").and_then(|v| v.as_array()) {
        for item in arr {
            let tok = item.as_str().ok_or(HandshakeRejectReason::ExecutionEnvironmentMismatch)?;
            push_unique(&mut backends, parse_strict_backend(tok)?);
        }
    }
    for tok in [qdnf.active_backend.as_deref(), health.anvil_backend.as_deref(),
        qdnf.compute_lane.as_deref(), health.compute_lane.as_deref()].into_iter().flatten()
    {
        push_unique(&mut backends, parse_strict_backend(tok)?);
    }
    if backends.is_empty() { return Err(HandshakeRejectReason::EmptyBackends); }
    let env_bool = |key: &str| env.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
    let has_r4_cap = env.get("capabilities").and_then(|v| v.as_array())
        .is_some_and(|arr| arr.iter().any(|c| c.as_str() == Some(OFFLOAD_PHASE_R4_FLAG)));
    let nonce_echo = env.get("nonce_echo")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .ok_or(HandshakeRejectReason::NonceMismatch)?
        .to_string();
    Ok(HostCapabilityAdvertisement {
        protocol_version,
        daemon_version: health.version.clone(),
        os_target,
        backends,
        supports_qmsh_v2: env_bool("supports_qmsh_v2"),
        supports_cuda_interop: env_bool("supports_cuda_interop"),
        supports_metal_shared_mem: env_bool("supports_metal_shared_mem"),
        supports_dx12_work_graphs: env_bool("supports_dx12_work_graphs"),
        live_compute_offload_ready: env_bool("live_compute_offload_ready") || has_r4_cap,
        nonce_echo,
        session_token_sha256: unpaired_token_digest(),
    })
}

const fn unpaired_token_digest() -> Option<String> {
    None
}

/// Attaches the SHA-256 digest of an authenticated paired session token before validation.
/// Fails closed if `pair.paired` is `false` or the session token is missing/whitespace.
pub fn attach_pair_token_digest(
    adv: &mut HostCapabilityAdvertisement,
    pair: &PairSessionResponse,
) -> Result<(), HandshakeRejectReason> {
    if !pair.paired {
        adv.session_token_sha256.take();
        return Err(HandshakeRejectReason::InvalidSessionTokenDigest);
    }
    let Some(token) = pair.session_token.as_deref().map(str::trim).filter(|t| !t.is_empty()) else {
        adv.session_token_sha256.take();
        return Err(HandshakeRejectReason::InvalidSessionTokenDigest);
    };
    adv.session_token_sha256 = Some(digest_session_token_sha256(token));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_accelerator::AcceleratorProbeInput;
    use crate::port_4242_bridge::{reconcile_discovery, BridgeExecutionMode, DEFAULT_DAEMON_BASE_URL};
    use serde_json::json;

    fn sample_health(env: serde_json::Value) -> DaemonHealthSnapshot {
        DaemonHealthSnapshot {
            status: "active".into(),
            engine: "qualia-core-db".into(),
            version: "0.0.41.35".into(),
            qdnf_active: true,
            anvil_backend: Some("vulkan".into()),
            compute_lane: Some("cuda".into()),
            execution_environment: env,
            ..Default::default()
        }
    }

    fn base_adv() -> HostCapabilityAdvertisement {
        HostCapabilityAdvertisement {
            protocol_version: HANDSHAKE_PROTOCOL_VERSION,
            daemon_version: "0.1.0".into(),
            os_target: HostOsTarget::Windows,
            backends: vec![AcceleratorBackend::Vulkan],
            supports_qmsh_v2: false,
            supports_cuda_interop: false,
            supports_metal_shared_mem: false,
            supports_dx12_work_graphs: false,
            live_compute_offload_ready: false,
            nonce_echo: "expected-nonce".into(),
            session_token_sha256: Some(digest_session_token_sha256("auth-token")),
        }
    }

    #[test]
    fn valid_handshake_selects_vulkan_cuda_and_gates_offload_to_r4() {
        let req = HandshakeRequest::new("world-host", "nonce-abc-123");
        let health = sample_health(json!({
            "protocol_version": 1, "os_target": "linux", "backends": ["dx12", "vulkan", "cuda"],
            "supports_qmsh_v2": true, "supports_cuda_interop": true,
            "live_compute_offload_ready": true, "nonce_echo": "nonce-abc-123",
            "session_token_sha256": "a".repeat(64)
        }));
        let qdnf = QdnfStatusSnapshot { qdnf_active: true, active_backend: Some("vulkan".into()), compute_lane: Some("cuda".into()), ..Default::default() };
        let mut adv = parse_handshake_from_health(&health, &qdnf, &req.nonce).unwrap();
        // /health must never pre-populate an unauthenticated session token digest.
        assert_eq!(adv.session_token_sha256, None);
        assert_eq!(validate_handshake_response(&req, &adv), Err(HandshakeRejectReason::InvalidSessionTokenDigest));
        attach_pair_token_digest(&mut adv, &PairSessionResponse { paired: true, session_token: Some("real-pair-token".into()), ..Default::default() }).unwrap();
        let session = validate_handshake_response(&req, &adv).unwrap();
        assert_eq!((session.preferred_backend, session.paired_compute_lane), (AcceleratorBackend::Vulkan, Some(AcceleratorBackend::Cuda)));
        assert!(!session.live_compute_offload_active && session.offload_deferred_to_r4);
        assert_eq!(session.session_token_sha256.as_deref(), Some(digest_session_token_sha256("real-pair-token").as_str()));
    }

    #[test]
    fn rejects_nonce_version_empty_backends_and_bad_digest() {
        let req = HandshakeRequest::new("world-host", "expected-nonce");
        let base = base_adv();
        let mut bad_nonce = base.clone(); bad_nonce.nonce_echo = "wrong".into();
        assert_eq!(validate_handshake_response(&req, &bad_nonce), Err(HandshakeRejectReason::NonceMismatch));
        let mut ws_nonce = base.clone(); ws_nonce.nonce_echo = "   ".into();
        assert_eq!(validate_handshake_response(&req, &ws_nonce), Err(HandshakeRejectReason::NonceMismatch));
        let mut bad_ver = base.clone(); bad_ver.protocol_version = 99;
        assert_eq!(validate_handshake_response(&req, &bad_ver), Err(HandshakeRejectReason::ProtocolVersionMismatch { expected: 1, actual: 99 }));
        let mut no_backends = base.clone(); no_backends.backends.clear();
        assert_eq!(validate_handshake_response(&req, &no_backends), Err(HandshakeRejectReason::EmptyBackends));
        let mut missing_digest = base.clone(); missing_digest.session_token_sha256 = None;
        assert_eq!(validate_handshake_response(&req, &missing_digest), Err(HandshakeRejectReason::InvalidSessionTokenDigest));
        let mut bad_digest = base.clone(); bad_digest.session_token_sha256 = Some("ZZZZ".into());
        assert_eq!(validate_handshake_response(&req, &bad_digest), Err(HandshakeRejectReason::InvalidSessionTokenDigest));
        let mut upper_digest = base; upper_digest.session_token_sha256 = Some("A".repeat(64));
        assert_eq!(validate_handshake_response(&req, &upper_digest), Err(HandshakeRejectReason::InvalidSessionTokenDigest));
    }

    #[test]
    fn rejects_missing_nonce_version_os_unpaired_token_and_cpu_only() {
        let qdnf = QdnfStatusSnapshot::default();
        let no_nonce = sample_health(json!({ "protocol_version": 1, "os_target": "linux" }));
        assert_eq!(parse_handshake_from_health(&no_nonce, &qdnf, "n1"), Err(HandshakeRejectReason::NonceMismatch));
        let non_str_nonce = sample_health(json!({ "protocol_version": 1, "os_target": "linux", "nonce_echo": 123 }));
        assert_eq!(parse_handshake_from_health(&non_str_nonce, &qdnf, "n1"), Err(HandshakeRejectReason::NonceMismatch));
        let no_ver = sample_health(json!({ "os_target": "linux", "nonce_echo": "n1" }));
        assert_eq!(parse_handshake_from_health(&no_ver, &qdnf, "n1"), Err(HandshakeRejectReason::ExecutionEnvironmentMismatch));
        let bad_ver = sample_health(json!({ "protocol_version": "1", "os_target": "linux", "nonce_echo": "n1" }));
        assert_eq!(parse_handshake_from_health(&bad_ver, &qdnf, "n1"), Err(HandshakeRejectReason::ExecutionEnvironmentMismatch));
        let no_os = sample_health(json!({ "protocol_version": 1, "nonce_echo": "n1" }));
        assert_eq!(parse_handshake_from_health(&no_os, &qdnf, "n1"), Err(HandshakeRejectReason::ExecutionEnvironmentMismatch));
        let bad_os = sample_health(json!({ "protocol_version": 1, "os_target": "plan9", "nonce_echo": "n1" }));
        assert_eq!(parse_handshake_from_health(&bad_os, &qdnf, "n1"), Err(HandshakeRejectReason::ExecutionEnvironmentMismatch));

        let mut adv = base_adv();
        assert_eq!(attach_pair_token_digest(&mut adv, &PairSessionResponse { paired: false, session_token: Some("tok".into()), ..Default::default() }), Err(HandshakeRejectReason::InvalidSessionTokenDigest));
        assert_eq!(adv.session_token_sha256, None);
        assert_eq!(attach_pair_token_digest(&mut adv, &PairSessionResponse { paired: true, session_token: Some("   ".into()), ..Default::default() }), Err(HandshakeRejectReason::InvalidSessionTokenDigest));
        assert_eq!(adv.session_token_sha256, None);

        let mut cpu_only = base_adv(); cpu_only.backends = vec![AcceleratorBackend::CpuFallback];
        let req = HandshakeRequest::new("world-host", "expected-nonce");
        assert_eq!(validate_handshake_response(&req, &cpu_only), Err(HandshakeRejectReason::NonHardwareBackendInAdvertisement(AcceleratorBackend::CpuFallback)));
        assert_eq!(select_preferred_native_lane(&[AcceleratorBackend::CpuFallback], false), Err(HandshakeRejectReason::NonHardwareBackendInAdvertisement(AcceleratorBackend::CpuFallback)));
        assert_eq!(select_preferred_native_lane(&[AcceleratorBackend::CpuFallback, AcceleratorBackend::Vulkan], false).unwrap().0, AcceleratorBackend::Vulkan);

        let wasm_probe = AcceleratorProbeInput { os: HostOsTarget::WebAssembly, webgpu_available: true, webgl2_available: true, ..Default::default() };
        let empty_pair = PairSessionResponse { paired: true, session_token: Some("  ".into()), ..Default::default() };
        let state = reconcile_discovery(DEFAULT_DAEMON_BASE_URL, Some(sample_health(json!({}))), None, Some(empty_pair), &wasm_probe, None);
        assert_eq!(state.execution_mode, BridgeExecutionMode::StandaloneWasmFallback);
        assert!(!state.paired && state.session_token.is_none());
    }

    #[test]
    fn decision_9_ordering_and_fake_backend_rejection() {
        assert_eq!(select_preferred_native_lane(&[AcceleratorBackend::Dx12, AcceleratorBackend::Metal], false).unwrap().0, AcceleratorBackend::Metal);
        assert_eq!(select_preferred_native_lane(&[AcceleratorBackend::Vulkan, AcceleratorBackend::Dx12], false).unwrap().0, AcceleratorBackend::Dx12);
        assert_eq!(select_preferred_native_lane(&[AcceleratorBackend::Vulkan], false).unwrap().0, AcceleratorBackend::Vulkan);
        assert_eq!(select_preferred_native_lane(&[AcceleratorBackend::Vulkan, AcceleratorBackend::Cuda], false).unwrap().1, Some(AcceleratorBackend::Cuda));
        let fake_health = sample_health(json!({ "protocol_version": 1, "os_target": "linux", "backends": ["mock-gpu"], "nonce_echo": "n1" }));
        assert!(matches!(parse_handshake_from_health(&fake_health, &QdnfStatusSnapshot::default(), "n1"), Err(HandshakeRejectReason::FakeOrStubBackend(_))));
    }
}
