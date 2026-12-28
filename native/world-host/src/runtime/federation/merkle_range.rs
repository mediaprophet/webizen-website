// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! 4 KiB-aligned `hmc-kit` Merkle-verified HTTP Range header, footer, and chunk proof verification
//! (`REQ-ASSET-02`, `SOTA-14A`).

#![allow(dead_code)]

use anvil_core::hmc_streaming::{AnvilHmcTierBudget, HmcStreamingError};
use anvil_core::maturity_gate::MaturityGateError;
use anvil_core::p64_residency::ResidencyError;
use hmc_kit::{
    compute_chunk_inclusion_proof, compute_merkle_root, verify_chunk_inclusion_proof,
    ChunkInclusionProof, Hmc1Header, HmcError, HmccChunkHeader, HMC_FLAG_PAGE_ALIGN_4096,
    HMC_FOOTER_PAYLOAD_LEN, HMC_KNOWN_CHUNK_FLAGS_MASK, HMC_KNOWN_HDR_FLAGS_MASK,
    HMC_MERKLE_FOOTER_CTX, HMC_PAGE_ALIGN, MAGIC_HMC1, MAGIC_HMCC, MAGIC_MERKLE_FOOTER,
    MAX_HMC_CHUNKS, MAX_MERKLE_LEAVES, STREAM_ID_MERKLE_FOOTER,
};
use ml_dsa::{
    EncodedSignature, MlDsa65, Signature as MlDsaSignature, VerifyingKey as MlDsaVerifyingKey,
};
use qualia_qdnf::is_valid_hmc_range_slice;
use serde::{Deserialize, Serialize};

/// Hard ceiling on initial streamed byte pull ratio before first usable render (`< 15%`).
pub const MAX_INITIAL_PULL_RATIO: f64 = 0.15;
pub const HMC1_HEADER_BYTES: u64 = 128;
pub const HMCC_DESC_BYTES: u64 = 64;

/// Inclusive HTTP `Range: bytes=start-end_inclusive` descriptor for a single fetch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByteRangeWindow {
    pub start: u64,
    pub end_inclusive: u64,
}

impl ByteRangeWindow {
    pub const fn new(start: u64, length: u64) -> Option<Self> {
        if length == 0 {
            return None;
        }
        match start.checked_add(length - 1) {
            Some(end_inclusive) => Some(Self { start, end_inclusive }),
            None => None,
        }
    }

    pub const fn byte_len(self) -> u64 {
        (self.end_inclusive - self.start) + 1
    }

    pub fn http_range_header(self) -> String {
        format!("bytes={}-{}", self.start, self.end_inclusive)
    }
}

/// Fail-closed errors from 4 KiB Merkle Range planning, Anvil gating, or chunk verification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MerkleRangeError {
    Hmc(HmcError),
    AnvilStreaming(HmcStreamingError),
    AnvilResidency(ResidencyError),
    MaturityGate(MaturityGateError),
    UnalignedRangeSlice { offset: u64, length: u64 },
    InvalidChunkIndex { index: usize, count: usize },
    InitialPullBudgetExceeded { initial_bytes: u64, total_bytes: u64 },
    MerkleTamperDetected { stream_id: u8, reason: HmcError },
    SignatureVerificationFailed,
}

impl core::fmt::Display for MerkleRangeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Hmc(e) => write!(f, "hmc-kit error: {e:?}"),
            Self::AnvilStreaming(e) => write!(f, "anvil-core streaming error: {e:?}"),
            Self::AnvilResidency(e) => write!(f, "anvil-core p64 residency error: {e:?}"),
            Self::MaturityGate(e) => write!(f, "anvil-core maturity gate rejected claim: {e:?}"),
            Self::UnalignedRangeSlice { offset, length } => {
                write!(f, "range slice ({offset}+{length}) violates 4 KiB alignment or bounds")
            }
            Self::InvalidChunkIndex { index, count } => {
                write!(f, "chunk index {index} out of bounds for {count} data chunks")
            }
            Self::InitialPullBudgetExceeded { initial_bytes, total_bytes } => {
                write!(f, "initial pull {initial_bytes}/{total_bytes} bytes exceeds 15% cap")
            }
            Self::MerkleTamperDetected { stream_id, reason } => {
                write!(f, "Merkle inclusion tamper on stream 0x{stream_id:02x}: {reason:?}")
            }
            Self::SignatureVerificationFailed => {
                f.write_str("ML-DSA-65 HMC1 Merkle footer signature verification failed")
            }
        }
    }
}

impl std::error::Error for MerkleRangeError {}

/// Verified `HMC1` v1.1 header + chunk directory + ML-DSA-65-attested Merkle root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedHmcManifest {
    pub header: Hmc1Header,
    pub data_chunks: Vec<HmccChunkHeader>,
    pub footer_chunk: HmccChunkHeader,
    pub header_and_table_bytes: u64,
    pub footer_bytes: u64,
}

impl VerifiedHmcManifest {
    pub fn total_bundle_bytes(&self) -> u64 {
        self.header.total_len
    }

    pub fn metadata_bytes_transferred(&self) -> u64 {
        self.header_and_table_bytes.saturating_add(self.footer_bytes)
    }

    pub fn chunk_range(&self, data_index: usize) -> Result<ByteRangeWindow, MerkleRangeError> {
        let ch = self.data_chunks.get(data_index).ok_or(MerkleRangeError::InvalidChunkIndex {
            index: data_index,
            count: self.data_chunks.len(),
        })?;
        if !is_valid_hmc_range_slice(ch.payload_offset, ch.payload_len, self.header.total_len) {
            return Err(MerkleRangeError::UnalignedRangeSlice {
                offset: ch.payload_offset,
                length: ch.payload_len,
            });
        }
        ByteRangeWindow::new(ch.payload_offset, ch.payload_len).ok_or(
            MerkleRangeError::UnalignedRangeSlice {
                offset: ch.payload_offset,
                length: ch.payload_len,
            },
        )
    }

    pub fn inclusion_proof(&self, data_index: usize) -> Result<ChunkInclusionProof, MerkleRangeError> {
        compute_chunk_inclusion_proof(&self.data_chunks, data_index).map_err(MerkleRangeError::Hmc)
    }
}

/// Receipt emitted after verifying a single 4 KiB-aligned streamed `.hmc` chunk payload.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedChunkReceipt {
    pub data_index: usize,
    pub stream_id: u8,
    pub payload_offset: u64,
    pub payload_len: u64,
    pub merkle_depth: u8,
    pub blake3_hex: String,
}

/// Initial Range window covering the 128-byte `HMC1` header plus up to `MAX_HMC_CHUNKS` descriptors.
pub const fn initial_header_probe_range() -> ByteRangeWindow {
    ByteRangeWindow {
        start: 0,
        end_inclusive: HMC1_HEADER_BYTES + (MAX_HMC_CHUNKS as u64) * HMCC_DESC_BYTES - 1,
    }
}

/// Locate the `STREAM_ID_MERKLE_FOOTER` byte range from the Phase-1 header + chunk table bytes.
pub fn locate_merkle_footer_range(header_and_table: &[u8]) -> Result<ByteRangeWindow, MerkleRangeError> {
    let hdr = Hmc1Header::try_from_slice(header_and_table).map_err(MerkleRangeError::Hmc)?;
    if hdr.magic != MAGIC_HMC1 {
        return Err(MerkleRangeError::Hmc(HmcError::InvalidMagic));
    }
    if hdr.version_major != 1 || hdr.version_minor != 1 {
        return Err(MerkleRangeError::Hmc(HmcError::UnsupportedVersion));
    }
    if hdr.page_align != HMC_PAGE_ALIGN as u32 {
        return Err(MerkleRangeError::Hmc(HmcError::UnalignedOffset));
    }
    let chunk_count = usize::from(hdr.chunk_count);
    if chunk_count < 2 || chunk_count > MAX_HMC_CHUNKS {
        return Err(MerkleRangeError::Hmc(HmcError::TooManyChunks));
    }
    let table_off = usize::try_from(hdr.chunk_table_offset)
        .map_err(|_| MerkleRangeError::Hmc(HmcError::IntegerOverflow))?;
    if table_off != 128 {
        return Err(MerkleRangeError::Hmc(HmcError::LengthMismatch));
    }
    let footer_desc_off = table_off + (chunk_count - 1) * 64;
    let footer = HmccChunkHeader::try_from_slice(
        header_and_table
            .get(footer_desc_off..footer_desc_off + 64)
            .ok_or(MerkleRangeError::Hmc(HmcError::BufferTooSmall))?,
    )
    .map_err(MerkleRangeError::Hmc)?;
    if footer.magic != MAGIC_HMCC || footer.stream_id != STREAM_ID_MERKLE_FOOTER {
        return Err(MerkleRangeError::Hmc(HmcError::FooterNotLast));
    }
    if footer.payload_len != HMC_FOOTER_PAYLOAD_LEN as u64
        || !is_valid_hmc_range_slice(footer.payload_offset, footer.payload_len, hdr.total_len)
    {
        return Err(MerkleRangeError::UnalignedRangeSlice {
            offset: footer.payload_offset,
            length: footer.payload_len,
        });
    }
    ByteRangeWindow::new(footer.payload_offset, footer.payload_len).ok_or(
        MerkleRangeError::UnalignedRangeSlice {
            offset: footer.payload_offset,
            length: footer.payload_len,
        },
    )
}

/// Verify the streamed `HMC1` header, chunk table, binary BLAKE3 Merkle root, and FIPS 204
/// `ML-DSA-65` footer signature before admitting any data chunk byte-range request.
pub fn verify_hmc1_header_and_footer(
    header_and_table: &[u8],
    footer_bytes: &[u8],
    issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
    budget: &AnvilHmcTierBudget,
) -> Result<VerifiedHmcManifest, MerkleRangeError> {
    let hdr = Hmc1Header::try_from_slice(header_and_table).map_err(MerkleRangeError::Hmc)?;
    if hdr.magic != MAGIC_HMC1 {
        return Err(MerkleRangeError::Hmc(HmcError::InvalidMagic));
    }
    if hdr.version_major != 1 || hdr.version_minor != 1 {
        return Err(MerkleRangeError::Hmc(HmcError::UnsupportedVersion));
    }
    if (hdr.flags & !HMC_KNOWN_HDR_FLAGS_MASK) != 0 || (hdr.flags & HMC_FLAG_PAGE_ALIGN_4096) == 0 {
        return Err(MerkleRangeError::Hmc(HmcError::UnsupportedFlags));
    }
    if hdr.page_align != HMC_PAGE_ALIGN as u32 || hdr.reserved != [0u8; 24] {
        return Err(MerkleRangeError::Hmc(HmcError::NonZeroPadding));
    }
    let chunk_count = usize::from(hdr.chunk_count);
    if chunk_count < 2 || chunk_count > MAX_HMC_CHUNKS {
        return Err(MerkleRangeError::Hmc(HmcError::TooManyChunks));
    }
    let table_len = (chunk_count as u64) * HMCC_DESC_BYTES;
    budget
        .validate_header_index_bytes(table_len + footer_bytes.len() as u64)
        .map_err(MerkleRangeError::AnvilStreaming)?;

    let mut data_chunks = Vec::with_capacity(chunk_count - 1);
    let mut footer_chunk = None;
    for i in 0..chunk_count {
        let off = 128 + i * 64;
        let ch = HmccChunkHeader::try_from_slice(
            header_and_table
                .get(off..off + 64)
                .ok_or(MerkleRangeError::Hmc(HmcError::BufferTooSmall))?,
        )
        .map_err(MerkleRangeError::Hmc)?;
        if ch.magic != MAGIC_HMCC || ch.reserved_pad != 0 {
            return Err(MerkleRangeError::Hmc(HmcError::InvalidMagic));
        }
        if (ch.flags & !HMC_KNOWN_CHUNK_FLAGS_MASK) != 0
            || (ch.flags & HMC_FLAG_PAGE_ALIGN_4096) == 0
        {
            return Err(MerkleRangeError::Hmc(HmcError::UnsupportedFlags));
        }
        if !is_valid_hmc_range_slice(ch.payload_offset, ch.payload_len, hdr.total_len) {
            return Err(MerkleRangeError::UnalignedRangeSlice {
                offset: ch.payload_offset,
                length: ch.payload_len,
            });
        }
        if ch.stream_id == STREAM_ID_MERKLE_FOOTER {
            if i != chunk_count - 1 {
                return Err(MerkleRangeError::Hmc(HmcError::FooterNotLast));
            }
            footer_chunk = Some(ch);
        } else {
            data_chunks.push(ch);
        }
    }
    let footer_chunk = footer_chunk.ok_or(MerkleRangeError::Hmc(HmcError::MissingFooter))?;
    if data_chunks.is_empty() || data_chunks.len() > MAX_MERKLE_LEAVES {
        return Err(MerkleRangeError::Hmc(HmcError::EmptyChunkList));
    }
    if compute_merkle_root(&data_chunks) != hdr.merkle_root {
        return Err(MerkleRangeError::Hmc(HmcError::DigestMismatch));
    }
    if footer_bytes.len() != HMC_FOOTER_PAYLOAD_LEN || footer_bytes[0..4] != MAGIC_MERKLE_FOOTER {
        return Err(MerkleRangeError::Hmc(HmcError::InvalidMagic));
    }
    if footer_bytes[6..8] != [0, 0] {
        return Err(MerkleRangeError::Hmc(HmcError::NonZeroPadding));
    }
    let declared_count = u16::from_le_bytes([footer_bytes[4], footer_bytes[5]]) as usize;
    if declared_count != data_chunks.len()
        || footer_bytes[8..40] != hdr.merkle_root
        || footer_bytes[40..72] != hdr.issuer_pk_digest
    {
        return Err(MerkleRangeError::Hmc(HmcError::DigestMismatch));
    }
    let enc_sig = EncodedSignature::<MlDsa65>::try_from(&footer_bytes[72..HMC_FOOTER_PAYLOAD_LEN])
        .map_err(|_| MerkleRangeError::SignatureVerificationFailed)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig)
        .ok_or(MerkleRangeError::SignatureVerificationFailed)?;
    if !issuer_vk.verify_with_context(&hdr.signing_digest(), HMC_MERKLE_FOOTER_CTX, &sig) {
        return Err(MerkleRangeError::SignatureVerificationFailed);
    }

    Ok(VerifiedHmcManifest {
        header: hdr,
        data_chunks,
        footer_chunk,
        header_and_table_bytes: HMC1_HEADER_BYTES + table_len,
        footer_bytes: footer_bytes.len() as u64,
    })
}

/// Verify a single HTTP 206 streamed chunk payload against the container's authenticated Merkle root.
/// Flipping even 1 bit in `range_payload` fails closed with `MerkleRangeError::MerkleTamperDetected`.
pub fn verify_ranged_chunk(
    manifest: &VerifiedHmcManifest,
    data_index: usize,
    range_payload: &[u8],
) -> Result<VerifiedChunkReceipt, MerkleRangeError> {
    let ch = manifest.data_chunks.get(data_index).ok_or(MerkleRangeError::InvalidChunkIndex {
        index: data_index,
        count: manifest.data_chunks.len(),
    })?;
    if !is_valid_hmc_range_slice(ch.payload_offset, ch.payload_len, manifest.header.total_len) {
        return Err(MerkleRangeError::UnalignedRangeSlice {
            offset: ch.payload_offset,
            length: ch.payload_len,
        });
    }
    let proof = manifest.inclusion_proof(data_index)?;
    verify_chunk_inclusion_proof(&manifest.header.merkle_root, ch, range_payload, &proof)
        .map_err(|reason| MerkleRangeError::MerkleTamperDetected {
            stream_id: ch.stream_id,
            reason,
        })?;
    let mut blake3_hex = String::with_capacity(64);
    for b in ch.blake3_hash {
        use core::fmt::Write as _;
        let _ = write!(&mut blake3_hex, "{b:02x}");
    }
    Ok(VerifiedChunkReceipt {
        data_index,
        stream_id: ch.stream_id,
        payload_offset: ch.payload_offset,
        payload_len: ch.payload_len,
        merkle_depth: proof.depth,
        blake3_hex,
    })
}
