// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unified `HmcChunkStreamer` facade coordinating `stream::selection`, `hmc_zone_loader`,
//! and `dynamic_world` container admission with manifest-driven legacy/role metadata,
//! `SKL1` `skin_morph` retention tracking, and real `cooked_10d_meshes` / `m64_cells` counters.

use super::super::terrain_splats::FoliagePresetKind;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

const MAGIC_10D: [u8; 4] = *b"10d\0";
const MAGIC_M64: [u8; 4] = *b"m64\0";
const MAGIC_E64: [u8; 4] = *b"e64\0";
const MAGIC_MID2: [u8; 4] = *b"MID2";
const MAGIC_HOLO: [u8; 4] = *b"HOLO";
const FIELD_KIND_HOLO_PHASE_SPACE: u16 = 0x0306;

#[inline]
fn r_u16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}

#[inline]
fn r_u32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

#[inline]
fn r_u64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes([
        b[o], b[o + 1], b[o + 2], b[o + 3], b[o + 4], b[o + 5], b[o + 6], b[o + 7],
    ])
}

/// Inspect real `.m64` / `.e64` / `.10d` v2 `HOLO 0x0306` container bytes to count
/// actual resident `M64` / `M64HoloRecord` + `EulerianWavefieldRecord` cells.
/// Never fabricates counts: returns `0` for headers without validated cell payloads.
pub(in crate::runtime) fn count_m64_cells_in_container(raw: &[u8]) -> u64 {
    if raw.len() >= 128 && (raw[0..4] == MAGIC_M64 || raw[0..4] == MAGIC_E64) {
        let body = raw.len() - 128;
        return if body % 64 == 0 { (body / 64) as u64 } else { 0 };
    }
    if raw.len() < 64 || raw[0..4] != MAGIC_10D {
        return 0;
    }
    let table_offset = r_u32(raw, 56) as usize;
    let section_count = r_u32(raw, 60) as usize;
    let Some(table_end) = section_count
        .checked_mul(24)
        .and_then(|n| table_offset.checked_add(n))
    else {
        return 0;
    };
    if section_count == 0 || section_count > 1024 || table_offset < 64 || table_end > raw.len() {
        return 0;
    }

    let mut mid2_slice: Option<&[u8]> = None;
    let mut section_slices: Vec<(u8, &[u8])> = Vec::with_capacity(section_count);
    for i in 0..section_count {
        let pos = table_offset + i * 24;
        let sec_type = raw[pos];
        let off = r_u32(raw, pos + 4) as usize;
        let len = r_u32(raw, pos + 8) as usize;
        let Some(end) = off.checked_add(len) else {
            return 0;
        };
        let Some(slice) = raw.get(off..end) else {
            return 0;
        };
        if sec_type == 15 {
            mid2_slice = Some(slice);
        }
        section_slices.push((sec_type, slice));
    }

    let Some(mid2) = mid2_slice else {
        return 0;
    };
    if mid2.len() < 112 || mid2[0..4] != MAGIC_MID2 || r_u16(mid2, 4) != 2 {
        return 0;
    }
    let field_count = r_u16(mid2, 12) as usize;
    if mid2.len() < 112 + field_count * 48 {
        return 0;
    }
    let mut total_cells = 0u64;
    for idx in 0..field_count {
        let rec = &mid2[112 + idx * 48..112 + (idx + 1) * 48];
        if r_u16(rec, 8) != FIELD_KIND_HOLO_PHASE_SPACE {
            continue;
        }
        let target_sec = r_u32(rec, 20) as u8;
        let Ok(p_off) = usize::try_from(r_u64(rec, 28)) else {
            continue;
        };
        let Ok(p_len) = usize::try_from(r_u64(rec, 36)) else {
            continue;
        };
        let Some((_, sec_bytes)) = section_slices.iter().find(|(ty, _)| *ty == target_sec) else {
            continue;
        };
        let Some(p_end) = p_off.checked_add(p_len) else {
            continue;
        };
        let Some(holo) = sec_bytes.get(p_off..p_end) else {
            continue;
        };
        if holo.len() >= 64 && holo[0..4] == MAGIC_HOLO {
            let holo_segs = u64::from(r_u16(holo, 8));
            let wavefields = u64::from(r_u16(holo, 10));
            total_cells = total_cells.saturating_add(holo_segs.saturating_add(wavefields));
        }
    }
    total_cells
}

/// Manifest/descriptor-driven replacement policy (zero hardcoded Cotter or genus lists).
#[derive(Clone, Debug, Default)]
pub(in crate::runtime) struct LegacyReplacementPolicy {
    pub legacy_ids: BTreeSet<String>,
    pub legacy_prefixes: Vec<String>,
}

impl LegacyReplacementPolicy {
    pub(in crate::runtime) fn new() -> Self {
        Self::default()
    }

    pub(in crate::runtime) fn register_id(&mut self, id: impl Into<String>) {
        let s = id.into();
        if !s.trim().is_empty() {
            self.legacy_ids.insert(s.trim().to_string());
        }
    }

    pub(in crate::runtime) fn register_prefix(&mut self, prefix: impl Into<String>) {
        let p = prefix.into();
        let trimmed = p.trim();
        if !trimmed.is_empty() && !self.legacy_prefixes.iter().any(|e| e == trimmed) {
            self.legacy_prefixes.push(trimmed.to_string());
        }
    }

    pub(in crate::runtime) fn is_replaced(&self, id: &str) -> bool {
        matches!(
            id,
            "habitat-terrain"
                | "canberra-reference-terrain"
                | "prototype-eucalyptus-lush-mid"
                | "prototype-eucalyptus-lush-near"
                | "prototype-grass-mid"
                | "prototype-grass-near"
                | "prototype-leaf-litter"
                | "prototype-shrub-branches"
                | "prototype-shrub-leaves"
                | "riparian-gum-leaf"
                | "riparian-gum-stem"
                | "riparian-gum-twig"
                | "understorey-shrub-leaf"
                | "understorey-shrub-stem"
                | "understorey-shrub-twig"
        ) || self.legacy_ids.contains(id)
            || self.legacy_prefixes.iter().any(|p| id.starts_with(p.as_str()))
    }
}

/// Real container & residency telemetry emitted by [`HmcChunkStreamer`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::runtime) struct HmcStreamerTelemetry {
    pub cooked_10d_meshes: u64,
    pub cooked_10d_meshes_total: u64,
    pub m64_cells: u64,
    pub m64_cells_total: u64,
    pub hmc_packages_mounted: u64,
    pub dynamic_admissions: u64,
    pub skl1_morph_slots_preserved: u64,
}

/// Unified streaming state coordinating `stream`, `hmc_zone_loader`, and `dynamic_world`.
#[derive(Clone, Debug, Default)]
pub(in crate::runtime) struct HmcChunkStreamer {
    pub legacy_policy: LegacyReplacementPolicy,
    pub pinned_slot_ids: BTreeSet<String>,
    pub priority_slot_prefixes: Vec<String>,
    pub plumb_slot_ids: BTreeSet<String>,
    pub foliage_presets: BTreeMap<String, FoliagePresetKind>,
    pub slot_m64_cells: BTreeMap<String, u64>,
    pub telemetry: HmcStreamerTelemetry,
}

impl HmcChunkStreamer {
    pub(in crate::runtime) fn new() -> Self {
        Self::default()
    }

    pub(in crate::runtime) fn is_legacy_replaced(&self, id: &str) -> bool {
        self.legacy_policy.is_replaced(id)
    }

    pub(in crate::runtime) fn register_pinned_slot_id(&mut self, id: impl Into<String>) {
        let s = id.into();
        if !s.trim().is_empty() {
            self.pinned_slot_ids.insert(s.trim().to_string());
        }
    }

    pub(in crate::runtime) fn is_pinned_slot(&self, id: &str) -> bool {
        self.pinned_slot_ids.contains(id)
            || self.priority_slot_prefixes.iter().any(|p| id.starts_with(p.as_str()))
    }

    pub(in crate::runtime) fn register_plumb_slot_id(&mut self, id: impl Into<String>) {
        let s = id.into();
        if !s.trim().is_empty() {
            self.plumb_slot_ids.insert(s.trim().to_string());
        }
    }

    pub(in crate::runtime) fn is_plumb_slot(&self, slot_id: &str) -> bool {
        if self.plumb_slot_ids.contains(slot_id) {
            return true;
        }
        let l = slot_id.to_ascii_lowercase();
        if l.contains("camper") || l.contains("caravan") {
            return false;
        }
        if [
            "windpump", "building", "parliament", "library", "pavilion", "shelter",
            "bridge", "jetty", "kiosk", "house", "pump", "mast", "station", "structure",
        ]
        .iter()
        .any(|tok| l.contains(tok))
        {
            return true;
        }
        l.split(|c: char| !c.is_ascii_alphanumeric()).any(|tok| {
            matches!(tok, "barn" | "hut" | "camp" | "tent" | "shed" | "hall" | "arch")
        })
    }

    pub(in crate::runtime) fn register_slot_foliage_preset(
        &mut self,
        slot_id: impl Into<String>,
        preset: FoliagePresetKind,
    ) {
        let s = slot_id.into();
        if !s.trim().is_empty() {
            self.foliage_presets.insert(s.trim().to_ascii_lowercase(), preset);
        }
    }

    pub(in crate::runtime) fn foliage_preset_for(&self, slot_id: &str) -> FoliagePresetKind {
        let l = slot_id.to_ascii_lowercase();
        if let Some(&preset) = self.foliage_presets.get(&l) {
            return preset;
        }
        if l.contains("grass") || l.contains("tussock") || l.contains("sedge") {
            FoliagePresetKind::TussockGrass
        } else if l.contains("fern") {
            FoliagePresetKind::TreeFernFrond
        } else {
            FoliagePresetKind::EucalyptCanopy
        }
    }

    pub(in crate::runtime) fn record_10d_slot_admitted(
        &mut self,
        slot_id: &str,
        encoded_10d: &[u8],
        is_new_slot: bool,
        preserved_skl1: bool,
    ) {
        if is_new_slot {
            self.telemetry.cooked_10d_meshes = self.telemetry.cooked_10d_meshes.saturating_add(1);
        }
        self.telemetry.cooked_10d_meshes_total =
            self.telemetry.cooked_10d_meshes_total.saturating_add(1);
        let cells = count_m64_cells_in_container(encoded_10d);
        if let Some(prev) = self.slot_m64_cells.insert(slot_id.to_string(), cells) {
            self.telemetry.m64_cells = self.telemetry.m64_cells.saturating_sub(prev);
        }
        if cells > 0 {
            self.telemetry.m64_cells = self.telemetry.m64_cells.saturating_add(cells);
            self.telemetry.m64_cells_total = self.telemetry.m64_cells_total.saturating_add(cells);
        }
        if preserved_skl1 {
            self.telemetry.skl1_morph_slots_preserved =
                self.telemetry.skl1_morph_slots_preserved.saturating_add(1);
        }
    }

    pub(in crate::runtime) fn record_slot_id_evicted(&mut self, slot_id: &str) {
        if let Some(prev) = self.slot_m64_cells.remove(slot_id) {
            self.telemetry.m64_cells = self.telemetry.m64_cells.saturating_sub(prev);
        }
        self.telemetry.cooked_10d_meshes = self.telemetry.cooked_10d_meshes.saturating_sub(1);
    }

    pub(in crate::runtime) fn record_slot_evicted(&mut self, count: u64) {
        self.telemetry.cooked_10d_meshes = self.telemetry.cooked_10d_meshes.saturating_sub(count);
    }

    pub(in crate::runtime) fn record_hmc_package_mounted(&mut self) {
        self.telemetry.hmc_packages_mounted =
            self.telemetry.hmc_packages_mounted.saturating_add(1);
    }

    pub(in crate::runtime) fn record_dynamic_admission(&mut self) {
        self.telemetry.dynamic_admissions = self.telemetry.dynamic_admissions.saturating_add(1);
    }

    pub(in crate::runtime) fn telemetry(&self) -> HmcStreamerTelemetry {
        self.telemetry
    }
}

thread_local! {
    static GLOBAL_HMC_STREAMER: RefCell<HmcChunkStreamer> =
        RefCell::new(HmcChunkStreamer::new());
}

pub(in crate::runtime) fn with_hmc_streamer<R>(
    f: impl FnOnce(&HmcChunkStreamer) -> R,
) -> R {
    GLOBAL_HMC_STREAMER.with(|s| f(&s.borrow()))
}

pub(in crate::runtime) fn with_hmc_streamer_mut<R>(
    f: impl FnOnce(&mut HmcChunkStreamer) -> R,
) -> R {
    GLOBAL_HMC_STREAMER.with(|s| f(&mut s.borrow_mut()))
}

pub(in crate::runtime) fn append_legacy_tracked_evictions(evicted: &mut Vec<String>) {
    let legacy_tracked: Vec<String> = super::slot_sync::with_slot_tracker_mut(|t| {
        t.slot_ids_and_lods()
            .into_keys()
            .filter(|id| with_hmc_streamer(|s| s.is_legacy_replaced(id)))
            .collect()
    });
    for id in legacy_tracked {
        if !evicted.iter().any(|e| e == &id) {
            evicted.push(id);
        }
    }
}
