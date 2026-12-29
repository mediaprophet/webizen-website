// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Phase R4 live `:4242` browser-to-native compute offload paired with `QMSH v2`
//! and Decision #9 lane selection.

use core::fmt;
use core::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::native_accelerator::AcceleratorBackend;
use crate::port_4242_bridge::handshake::{
    select_preferred_native_lane, HandshakeRejectReason, VerifiedHostSession,
};

pub const OFFLOAD_PROTOCOL_VERSION: u16 = 1;
pub const MAX_OFFLOAD_PAYLOAD_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_OFFLOAD_DEADLINE_MS: u32 = 30_000;

static NEXT_DISPATCH_JOB_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OffloadJobKind {
    QmshV2Transcode,
    HydraulicErosion,
    OceanFftStep,
    PyrolysisStep,
    P64NtcDecode,
    H6SubframeAccum,
}

impl OffloadJobKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::QmshV2Transcode => "qmsh-v2-transcode",
            Self::HydraulicErosion => "hydraulic-erosion",
            Self::OceanFftStep => "ocean-fft-step",
            Self::PyrolysisStep => "pyrolysis-step",
            Self::P64NtcDecode => "p64-ntc-decode",
            Self::H6SubframeAccum => "h6-subframe-accum",
        }
    }

    pub const fn max_payload_bytes(self) -> usize {
        match self {
            Self::QmshV2Transcode => 64 * 1024 * 1024,
            Self::HydraulicErosion => 32 * 1024 * 1024,
            Self::OceanFftStep => 16 * 1024 * 1024,
            Self::PyrolysisStep => 24 * 1024 * 1024,
            Self::P64NtcDecode => 48 * 1024 * 1024,
            Self::H6SubframeAccum => 64 * 1024 * 1024,
        }
    }

    pub const fn default_deadline_ms(self) -> u32 {
        match self {
            Self::QmshV2Transcode => 5_000,
            Self::HydraulicErosion => 15_000,
            Self::OceanFftStep => 1_000,
            Self::PyrolysisStep => 10_000,
            Self::P64NtcDecode => 8_000,
            Self::H6SubframeAccum => 4_000,
        }
    }

    pub const fn requires_qmsh_v2(self) -> bool {
        matches!(self, Self::QmshV2Transcode)
    }
}

/// Castagnoli CRC-32C checksum matching `qualia-core-db::cluster_sync::compute_crc32c`.
pub fn compute_crc32c(bytes: &[u8]) -> u32 {
    const POLY: u32 = 0x82F6_3B78;
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (POLY & mask);
        }
    }
    !crc
}

/// Lowercase hex SHA-256 payload digest for authenticated offload headers.
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use core::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn is_lower_hex_sha256(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b.iter()).fold(0u8, |acc, (&x, &y)| acc | (x ^ y)) == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffloadRequestHeader {
    pub protocol_version: u16,
    pub job_id: u64,
    pub job: OffloadJobKind,
    pub session_token_sha256: String,
    pub payload_bytes: usize,
    pub payload_crc32c: u32,
    pub payload_sha256_hex: String,
    pub deadline_ms: u32,
    pub prefer_zero_copy_qmsh_v2: bool,
}

impl OffloadRequestHeader {
    pub fn build(
        session: &VerifiedHostSession,
        job_id: u64,
        job: OffloadJobKind,
        payload: &[u8],
        deadline_ms: u32,
    ) -> Result<Self, OffloadRejectReason> {
        let token = session
            .session_token_sha256
            .as_deref()
            .filter(|d| is_lower_hex_sha256(d))
            .ok_or(OffloadRejectReason::MissingOrInvalidTokenDigest)?;
        Ok(Self {
            protocol_version: OFFLOAD_PROTOCOL_VERSION,
            job_id,
            job,
            session_token_sha256: token.to_string(),
            payload_bytes: payload.len(),
            payload_crc32c: compute_crc32c(payload),
            payload_sha256_hex: compute_sha256_hex(payload),
            deadline_ms,
            prefer_zero_copy_qmsh_v2: session.supports_qmsh_v2,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffloadResponseHeader {
    pub protocol_version: u16,
    pub job_id: u64,
    pub job: OffloadJobKind,
    pub lane: AcceleratorBackend,
    pub paired_compute_lane: Option<AcceleratorBackend>,
    pub zero_copy_qmsh_v2: bool,
    pub result_bytes: usize,
    pub result_crc32c: u32,
    pub result_sha256_hex: String,
    pub elapsed_ms: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OffloadRejectReason {
    ProtocolVersionMismatch { expected: u16, actual: u16 },
    MissingOrInvalidTokenDigest,
    SessionTokenMismatch,
    ZeroJobId,
    NonMonotonicJobId { last_job_id: u64, attempted_job_id: u64 },
    PayloadEmpty,
    PayloadTooLarge { actual: usize, max: usize },
    InvalidDeadlineMs { deadline_ms: u32, max_ms: u32 },
    PayloadCrc32cMismatch { expected: u32, actual: u32 },
    PayloadSha256Mismatch,
    OffloadNotEnabledOnSession,
    QmshV2Unsupported,
    InvalidLane(HandshakeRejectReason),
    DeadlineExceeded { elapsed_ms: u32, deadline_ms: u32 },
}

impl fmt::Display for OffloadRejectReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for OffloadRejectReason {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OffloadDispatchDecision {
    NativeOffload {
        lane: AcceleratorBackend,
        paired_compute_lane: Option<AcceleratorBackend>,
        job_id: u64,
        job: OffloadJobKind,
        zero_copy_qmsh_v2: bool,
        lane_rationale: String,
    },
    StandaloneBrowserFallback {
        job: OffloadJobKind,
        reason: &'static str,
    },
}

/// Plans Phase R4 dispatch for one job without breaking disconnected browser visitors.
/// Never fails hard when `session` is absent or lacks the R4 offload flag.
pub fn plan_offload_dispatch(
    session: Option<&VerifiedHostSession>,
    job: OffloadJobKind,
    payload_bytes: usize,
) -> OffloadDispatchDecision {
    let Some(session) = session else {
        return OffloadDispatchDecision::StandaloneBrowserFallback {
            job,
            reason: "no-verified-4242-session",
        };
    };
    if !(session.offload_deferred_to_r4 || session.live_compute_offload_active) {
        return OffloadDispatchDecision::StandaloneBrowserFallback {
            job,
            reason: "session-lacks-r4-offload-capability",
        };
    }
    let has_valid_token = session
        .session_token_sha256
        .as_deref()
        .is_some_and(is_lower_hex_sha256);
    if !has_valid_token {
        return OffloadDispatchDecision::StandaloneBrowserFallback {
            job,
            reason: "missing-session-token-digest",
        };
    }
    if payload_bytes == 0 || payload_bytes > job.max_payload_bytes() {
        return OffloadDispatchDecision::StandaloneBrowserFallback {
            job,
            reason: "payload-outside-offload-bounds",
        };
    }
    if job.requires_qmsh_v2() && !session.supports_qmsh_v2 {
        return OffloadDispatchDecision::StandaloneBrowserFallback {
            job,
            reason: "qmsh-v2-unsupported",
        };
    }
    let Ok((lane, paired_compute_lane, lane_rationale)) =
        select_preferred_native_lane(&session.backends, session.supports_cuda_interop)
    else {
        return OffloadDispatchDecision::StandaloneBrowserFallback {
            job,
            reason: "no-eligible-decision-9-hardware-lane",
        };
    };
    let job_id = NEXT_DISPATCH_JOB_ID.fetch_add(1, Ordering::Relaxed);
    OffloadDispatchDecision::NativeOffload {
        lane,
        paired_compute_lane,
        job_id,
        job,
        zero_copy_qmsh_v2: session.supports_qmsh_v2,
        lane_rationale,
    }
}

/// Fail-closed header and payload validator for live `:4242` R4 compute offload requests.
pub fn validate_offload_request(
    session: &VerifiedHostSession,
    header: &OffloadRequestHeader,
    payload: &[u8],
    last_job_id: u64,
) -> Result<(AcceleratorBackend, Option<AcceleratorBackend>, String), OffloadRejectReason> {
    if header.protocol_version != OFFLOAD_PROTOCOL_VERSION {
        return Err(OffloadRejectReason::ProtocolVersionMismatch {
            expected: OFFLOAD_PROTOCOL_VERSION,
            actual: header.protocol_version,
        });
    }
    if !(session.offload_deferred_to_r4 || session.live_compute_offload_active) {
        return Err(OffloadRejectReason::OffloadNotEnabledOnSession);
    }
    let expected_token = session
        .session_token_sha256
        .as_deref()
        .filter(|d| is_lower_hex_sha256(d))
        .ok_or(OffloadRejectReason::MissingOrInvalidTokenDigest)?;
    if !is_lower_hex_sha256(&header.session_token_sha256) {
        return Err(OffloadRejectReason::MissingOrInvalidTokenDigest);
    }
    if !constant_time_eq(header.session_token_sha256.as_bytes(), expected_token.as_bytes()) {
        return Err(OffloadRejectReason::SessionTokenMismatch);
    }
    if header.job_id == 0 {
        return Err(OffloadRejectReason::ZeroJobId);
    }
    if header.job_id <= last_job_id {
        return Err(OffloadRejectReason::NonMonotonicJobId {
            last_job_id,
            attempted_job_id: header.job_id,
        });
    }
    if header.payload_bytes == 0 || payload.is_empty() {
        return Err(OffloadRejectReason::PayloadEmpty);
    }
    let max_bytes = header.job.max_payload_bytes().min(MAX_OFFLOAD_PAYLOAD_BYTES);
    if header.payload_bytes != payload.len() || payload.len() > max_bytes {
        return Err(OffloadRejectReason::PayloadTooLarge {
            actual: payload.len().max(header.payload_bytes),
            max: max_bytes,
        });
    }
    if header.deadline_ms == 0 || header.deadline_ms > MAX_OFFLOAD_DEADLINE_MS {
        return Err(OffloadRejectReason::InvalidDeadlineMs {
            deadline_ms: header.deadline_ms,
            max_ms: MAX_OFFLOAD_DEADLINE_MS,
        });
    }
    if header.job.requires_qmsh_v2() && !session.supports_qmsh_v2 {
        return Err(OffloadRejectReason::QmshV2Unsupported);
    }
    let actual_crc = compute_crc32c(payload);
    if actual_crc != header.payload_crc32c {
        return Err(OffloadRejectReason::PayloadCrc32cMismatch {
            expected: header.payload_crc32c,
            actual: actual_crc,
        });
    }
    if !is_lower_hex_sha256(&header.payload_sha256_hex)
        || !constant_time_eq(
            compute_sha256_hex(payload).as_bytes(),
            header.payload_sha256_hex.as_bytes(),
        )
    {
        return Err(OffloadRejectReason::PayloadSha256Mismatch);
    }
    select_preferred_native_lane(&session.backends, session.supports_cuda_interop)
        .map_err(OffloadRejectReason::InvalidLane)
}

/// Validates and constructs an authenticated response header matching an accepted request.
pub fn build_offload_response_header(
    request: &OffloadRequestHeader,
    lane: AcceleratorBackend,
    paired_compute_lane: Option<AcceleratorBackend>,
    zero_copy_qmsh_v2: bool,
    result_payload: &[u8],
    elapsed_ms: u32,
) -> Result<OffloadResponseHeader, OffloadRejectReason> {
    if elapsed_ms > request.deadline_ms {
        return Err(OffloadRejectReason::DeadlineExceeded {
            elapsed_ms,
            deadline_ms: request.deadline_ms,
        });
    }
    let max_bytes = request.job.max_payload_bytes().min(MAX_OFFLOAD_PAYLOAD_BYTES);
    if result_payload.len() > max_bytes {
        return Err(OffloadRejectReason::PayloadTooLarge {
            actual: result_payload.len(),
            max: max_bytes,
        });
    }
    if request.prefer_zero_copy_qmsh_v2 && request.job.requires_qmsh_v2() && !zero_copy_qmsh_v2 {
        return Err(OffloadRejectReason::QmshV2Unsupported);
    }
    Ok(OffloadResponseHeader {
        protocol_version: OFFLOAD_PROTOCOL_VERSION,
        job_id: request.job_id,
        job: request.job,
        lane,
        paired_compute_lane,
        zero_copy_qmsh_v2,
        result_bytes: result_payload.len(),
        result_crc32c: compute_crc32c(result_payload),
        result_sha256_hex: compute_sha256_hex(result_payload),
        elapsed_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_accelerator::HostOsTarget;
    use crate::port_4242_bridge::handshake::digest_session_token_sha256;

    fn sample_session(r4_ready: bool, backends: Vec<AcceleratorBackend>, cuda_interop: bool) -> VerifiedHostSession {
        VerifiedHostSession {
            protocol_version: 1, daemon_version: "0.0.41.35".into(), os_target: HostOsTarget::Linux,
            preferred_backend: backends[0], paired_compute_lane: cuda_interop.then_some(AcceleratorBackend::Cuda),
            backends, supports_qmsh_v2: true, supports_cuda_interop: cuda_interop,
            supports_metal_shared_mem: false, supports_dx12_work_graphs: false,
            live_compute_offload_active: false, offload_deferred_to_r4: r4_ready,
            session_token_sha256: Some(digest_session_token_sha256("real-r4-token")),
            lane_rationale: "decision-9:test".into(),
        }
    }

    #[test]
    fn authenticated_session_promotes_to_decision_9_native_offload() {
        let s = sample_session(true, vec![AcceleratorBackend::Dx12, AcceleratorBackend::Vulkan, AcceleratorBackend::Cuda], true);
        let d = plan_offload_dispatch(Some(&s), OffloadJobKind::QmshV2Transcode, 4096);
        match d {
            OffloadDispatchDecision::NativeOffload { lane, paired_compute_lane, job_id, job, zero_copy_qmsh_v2, lane_rationale } => {
                assert_eq!((lane, paired_compute_lane, job), (AcceleratorBackend::Vulkan, Some(AcceleratorBackend::Cuda), OffloadJobKind::QmshV2Transcode));
                assert!(job_id >= 1 && zero_copy_qmsh_v2 && lane_rationale == "decision-9:vulkan+cuda");
            }
            other => panic!("expected NativeOffload, got {other:?}"),
        }
    }

    #[test]
    fn disconnected_or_unflagged_session_falls_back_cleanly() {
        assert!(matches!(plan_offload_dispatch(None, OffloadJobKind::OceanFftStep, 1024), OffloadDispatchDecision::StandaloneBrowserFallback { .. }));
        let unflagged = sample_session(false, vec![AcceleratorBackend::Metal], false);
        assert!(matches!(plan_offload_dispatch(Some(&unflagged), OffloadJobKind::HydraulicErosion, 1024), OffloadDispatchDecision::StandaloneBrowserFallback { reason: "session-lacks-r4-offload-capability", .. }));
        let mut no_token = sample_session(true, vec![AcceleratorBackend::Metal], false);
        no_token.session_token_sha256 = None;
        assert!(matches!(plan_offload_dispatch(Some(&no_token), OffloadJobKind::PyrolysisStep, 1024), OffloadDispatchDecision::StandaloneBrowserFallback { reason: "missing-session-token-digest", .. }));
    }

    #[test]
    fn strict_validation_enforces_token_monotonic_id_size_and_checksums() {
        let s = sample_session(true, vec![AcceleratorBackend::Dx12, AcceleratorBackend::Metal], false);
        let payload = b"qmsh-v2-payload-bytes";
        let req = OffloadRequestHeader::build(&s, 1, OffloadJobKind::P64NtcDecode, payload, 1_000).unwrap();
        let (lane, _, _) = validate_offload_request(&s, &req, payload, 0).unwrap();
        assert_eq!(lane, AcceleratorBackend::Metal);
        let resp = build_offload_response_header(&req, lane, None, true, b"ok", 12).unwrap();
        assert_eq!((resp.job_id, resp.result_crc32c), (1, compute_crc32c(b"ok")));
        assert_eq!(validate_offload_request(&s, &req, payload, 1), Err(OffloadRejectReason::NonMonotonicJobId { last_job_id: 1, attempted_job_id: 1 }));
        let mut wrong_tok = req.clone();
        wrong_tok.session_token_sha256 = digest_session_token_sha256("other-token");
        assert_eq!(validate_offload_request(&s, &wrong_tok, payload, 0), Err(OffloadRejectReason::SessionTokenMismatch));
        let mut bad_crc = req.clone();
        bad_crc.payload_crc32c ^= 0xFF;
        assert!(matches!(validate_offload_request(&s, &bad_crc, payload, 0), Err(OffloadRejectReason::PayloadCrc32cMismatch { .. })));
        let mut oversized = req;
        oversized.payload_bytes = OffloadJobKind::P64NtcDecode.max_payload_bytes() + 1;
        assert!(matches!(validate_offload_request(&s, &oversized, payload, 0), Err(OffloadRejectReason::PayloadTooLarge { .. })));
    }

    #[test]
    fn decision_9_lane_ordering_in_offload_dispatch() {
        let metal = sample_session(true, vec![AcceleratorBackend::Dx12, AcceleratorBackend::Metal], false);
        assert!(matches!(plan_offload_dispatch(Some(&metal), OffloadJobKind::H6SubframeAccum, 2048), OffloadDispatchDecision::NativeOffload { lane: AcceleratorBackend::Metal, .. }));
        let dx12 = sample_session(true, vec![AcceleratorBackend::Vulkan, AcceleratorBackend::Dx12], false);
        assert!(matches!(plan_offload_dispatch(Some(&dx12), OffloadJobKind::H6SubframeAccum, 2048), OffloadDispatchDecision::NativeOffload { lane: AcceleratorBackend::Dx12, .. }));
        let vulkan = sample_session(true, vec![AcceleratorBackend::Vulkan], false);
        assert!(matches!(plan_offload_dispatch(Some(&vulkan), OffloadJobKind::H6SubframeAccum, 2048), OffloadDispatchDecision::NativeOffload { lane: AcceleratorBackend::Vulkan, .. }));
    }
}
