// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! `anvil-core::{hmc_streaming, p64_residency, maturity_gate}` progressive `.hmc` range governor
//! enforcing `< 15%` initial pull admission before first usable render (`REQ-ASSET-02`, `SOTA-14A`).

#![allow(dead_code)]

use super::merkle_range::{ByteRangeWindow, MerkleRangeError, MAX_INITIAL_PULL_RATIO};
use anvil_core::hmc_streaming::{
    filter_range_chunks, select_streaming_tier_for_distance, AnvilHardwareTier, AnvilHmcTierBudget,
    HmcChunkSliceRequest, HmcStreamingTier, HMC_PAGE_ALIGN_4096,
};
use anvil_core::maturity_gate::{validate_maturity_claim, CommonsMaturityTier, MaturityGateClaim};
use anvil_core::node_profile::NodeProfile64;
use anvil_core::p64_residency::{
    plan_matryoshka_prefetch, AnvilP64ResidencyScheduler, MatryoshkaPrefetchPlan, P64MemoryTier,
    P64ResidencyPhase, P64SlotKind,
};
use hmc_kit::MAX_HMC_CHUNKS;

/// Planned progressive HTTP 206 fetch batch governed by `AnvilHmcTierBudget` & `< 15%` initial pull.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MerkleRangePlan {
    pub hardware_tier: AnvilHardwareTier,
    pub selected_tier: HmcStreamingTier,
    pub admitted_slices: Vec<(usize, ByteRangeWindow)>,
    pub initial_pull_bytes: u64,
    pub total_bundle_bytes: u64,
    pub matryoshka_prefetch: Option<MatryoshkaPrefetchPlan>,
}

impl MerkleRangePlan {
    pub fn initial_pull_ratio(&self) -> f64 {
        if self.total_bundle_bytes == 0 {
            1.0
        } else {
            self.initial_pull_bytes as f64 / self.total_bundle_bytes as f64
        }
    }
}

/// Progressive `.hmc` Range streaming governor combining `anvil-core::{hmc_streaming, p64_residency,
/// maturity_gate}` with `< 15%` initial pull admission before first usable render.
pub struct ProgressiveRangeBudgetGuard {
    pub budget: AnvilHmcTierBudget,
    pub residency: AnvilP64ResidencyScheduler<16>,
}

impl ProgressiveRangeBudgetGuard {
    pub fn for_hardware_tier(tier: AnvilHardwareTier, phase: P64ResidencyPhase) -> Self {
        let budget = AnvilHmcTierBudget::for_hardware_tier(tier);
        let residency = AnvilP64ResidencyScheduler::<16>::new(
            NodeProfile64::empty(),
            phase,
            budget.max_resident_chunk_bytes,
            budget.max_resident_chunk_bytes.saturating_mul(2),
            budget.max_resident_chunk_bytes.saturating_mul(8),
        );
        Self { budget, residency }
    }

    /// Fail-closed `M0`–`M3` maturity claim verification prior to mounting streamed content.
    pub fn check_maturity(&self, claim: &MaturityGateClaim) -> Result<(), MerkleRangeError> {
        validate_maturity_claim(claim).map_err(MerkleRangeError::MaturityGate)
    }

    /// Plan an Anvil-governed 4 KiB-aligned progressive byte-range fetch batch, optionally
    /// enforcing the `< 15%` initial pull ceiling before first usable render.
    #[allow(clippy::too_many_arguments)]
    pub fn plan_chunk_ranges(
        &mut self,
        slot_id: u64,
        candidates: &[(usize, HmcChunkSliceRequest)],
        total_bundle_bytes: u64,
        metadata_bytes: u64,
        distance_m: f64,
        object_radius_m: f64,
        closing_speed_mm_per_s: u32,
        micro_lens_active: bool,
        maturity_claim: &MaturityGateClaim,
        enforce_initial_pull_cap: bool,
    ) -> Result<MerkleRangePlan, MerkleRangeError> {
        self.check_maturity(maturity_claim)?;
        let selected_tier = select_streaming_tier_for_distance(
            distance_m,
            object_radius_m,
            micro_lens_active,
            &self.budget,
        );
        let raw_reqs: Vec<HmcChunkSliceRequest> = candidates.iter().map(|(_, r)| *r).collect();
        let mut filtered = [HmcChunkSliceRequest::new(
            HmcStreamingTier::Tier4DistantHorizonProxy,
            HMC_PAGE_ALIGN_4096,
            HMC_PAGE_ALIGN_4096,
        ); MAX_HMC_CHUNKS];
        let cap = raw_reqs.len().min(MAX_HMC_CHUNKS);
        let kept = filter_range_chunks(&raw_reqs, selected_tier, &self.budget, &mut filtered[..cap])
            .map_err(MerkleRangeError::AnvilStreaming)?;

        let mut admitted_slices = Vec::with_capacity(kept);
        let mut chunk_bytes = 0u64;
        for req in &filtered[..kept] {
            if let Some((idx, _)) = candidates.iter().find(|(_, c)| c == req) {
                let win = ByteRangeWindow::new(req.byte_offset, req.byte_length).ok_or(
                    MerkleRangeError::UnalignedRangeSlice {
                        offset: req.byte_offset,
                        length: req.byte_length,
                    },
                )?;
                chunk_bytes = chunk_bytes.saturating_add(win.byte_len());
                admitted_slices.push((*idx, win));
            }
        }
        let initial_pull_bytes = metadata_bytes.saturating_add(chunk_bytes);
        if enforce_initial_pull_cap
            && total_bundle_bytes > 0
            && (initial_pull_bytes as f64 / total_bundle_bytes as f64) >= MAX_INITIAL_PULL_RATIO
        {
            return Err(MerkleRangeError::InitialPullBudgetExceeded {
                initial_bytes: initial_pull_bytes,
                total_bytes: total_bundle_bytes,
            });
        }

        let matryoshka_prefetch = if total_bundle_bytes >= 4 * HMC_PAGE_ALIGN_4096 {
            let q = total_bundle_bytes / 4;
            let lod_offsets = [q, q * 2, q * 3, total_bundle_bytes];
            let dist_mm = (distance_m.max(0.0) * 1000.0).min(u32::MAX as f64) as u32;
            let plan = plan_matryoshka_prefetch(
                selected_tier.as_u8().min(3),
                dist_mm,
                closing_speed_mm_per_s,
                &lod_offsets,
                total_bundle_bytes,
            )
            .map_err(MerkleRangeError::AnvilResidency)?;
            if chunk_bytes > 0 && self.residency.get_slot(slot_id).is_none() {
                let b = chunk_bytes.min(total_bundle_bytes).max(1);
                let _ = self.residency.mount_slot(
                    slot_id,
                    P64SlotKind::CompactFieldHost,
                    P64MemoryTier::WarmHostRamMmap,
                    b,
                    [b, b, b, b],
                );
            }
            Some(plan)
        } else {
            None
        };

        Ok(MerkleRangePlan {
            hardware_tier: self.budget.hardware_tier,
            selected_tier,
            admitted_slices,
            initial_pull_bytes,
            total_bundle_bytes,
            matryoshka_prefetch,
        })
    }
}

/// Convenience helper constructing an attested `M2` claim (non-agent, non-HEX spectra).
pub const fn attested_m2_claim() -> MaturityGateClaim {
    MaturityGateClaim {
        tier: CommonsMaturityTier::M2PhysicsAndPhenomenonCoupled,
        attested_solely_by_probabilistic_agent: false,
        uses_legacy_hex_color_fallback: false,
    }
}
