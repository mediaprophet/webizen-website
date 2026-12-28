// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Incremental `O(delta)` `QualiaPortal` asset-slot residency adapter (`REQ-RENDER-01`).
//! Uses `add_asset_slot`, `swap_asset_lod`, `remove_asset_slot`, `set_slot_instances`,
//! and `evict_lru_slots` so updating or swapping slot B never re-merges or resets slot A.

use super::super::instances::Placement;
use super::super::*;
use qualia_core_db::render::portal::slot_residency::{AssetSlotHandle, SlotTransform};
use std::collections::BTreeMap;

/// Action chosen for a single slot during an incremental residency tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runtime) enum SlotDeltaOp {
    Add,
    SwapLod,
    KeepUnchanged,
}

/// Pure delta classification comparing existing `(sha256, lod_level)` against desired.
pub(in crate::runtime) fn classify_slot_op(
    existing: Option<(&str, u8)>,
    desired_sha256: &str,
    desired_lod: u8,
) -> SlotDeltaOp {
    match existing {
        None => SlotDeltaOp::Add,
        Some((sha, lod)) if sha.eq_ignore_ascii_case(desired_sha256) && lod == desired_lod => {
            SlotDeltaOp::KeepUnchanged
        }
        Some(_) => SlotDeltaOp::SwapLod,
    }
}

/// Convert a world-space [`Placement`] (`f64`) into a GPU [`SlotTransform`] (`f32`).
pub(in crate::runtime) fn placement_to_slot_transform(p: &Placement) -> SlotTransform {
    SlotTransform {
        translation: [
            p.translation[0] as f32,
            p.translation[1] as f32,
            p.translation[2] as f32,
        ],
        rotation: [
            p.rotation[0] as f32,
            p.rotation[1] as f32,
            p.rotation[2] as f32,
            p.rotation[3] as f32,
        ],
        scale: [p.scale[0] as f32, p.scale[1] as f32, p.scale[2] as f32],
    }
}

/// Build `SlotTransform` slice for a slot (keeping identity transform when uninstanced so
/// `PortalGpu::record_resident_slots_*` renders the mesh once at authored origin).
pub(in crate::runtime) fn placements_to_slot_transforms(placements: &[Placement]) -> Vec<SlotTransform> {
    if placements.is_empty() {
        vec![SlotTransform::identity()]
    } else {
        placements.iter().map(placement_to_slot_transform).collect()
    }
}

#[derive(Clone, Debug)]
pub(in crate::runtime) struct TrackedSlot {
    pub sha256: String,
    pub lod_level: u8,
    pub handle: AssetSlotHandle,
    pub instance_count: usize,
    pub placements: Vec<Placement>,
}

#[derive(Default)]
pub(in crate::runtime) struct SlotResidencyTracker {
    slots: BTreeMap<String, TrackedSlot>,
}

thread_local! {
    static GLOBAL_SLOT_TRACKER: RefCell<SlotResidencyTracker> =
        RefCell::new(SlotResidencyTracker::default());
}

impl SlotResidencyTracker {
    pub(in crate::runtime) fn get(&self, id: &str) -> Option<&TrackedSlot> {
        self.slots.get(id)
    }

    pub(in crate::runtime) fn clear_local(&mut self) {
        self.slots.clear();
    }

    pub(in crate::runtime) fn placements_for(&self, id: &str) -> Option<&[Placement]> {
        self.slots.get(id).map(|s| s.placements.as_slice())
    }

    pub(in crate::runtime) fn unchanged_resident_bytes(
        &self,
        slot_id: &str,
        desired_sha256: &str,
        desired_lod: u8,
    ) -> Option<u64> {
        let tracked = self.slots.get(slot_id)?;
        if classify_slot_op(
            Some((tracked.sha256.as_str(), tracked.lod_level)),
            desired_sha256,
            desired_lod,
        ) == SlotDeltaOp::KeepUnchanged
        {
            Some(tracked.handle.resident_bytes)
        } else {
            None
        }
    }

    pub(in crate::runtime) fn slot_ids_and_lods(&self) -> BTreeMap<String, u8> {
        self.slots
            .iter()
            .map(|(id, t)| (id.clone(), t.lod_level))
            .collect()
    }

    pub(in crate::runtime) fn upsert_slot(
        &mut self,
        portal: &mut QualiaPortal,
        slot_id: &str,
        encoded_10d: &[u8],
        sha256: &str,
        rgba: [f32; 4],
        lod_level: u8,
        placements: &[Placement],
    ) -> Result<(SlotDeltaOp, AssetSlotHandle), String> {
        let existing_key = self
            .slots
            .get(slot_id)
            .map(|t| (t.sha256.as_str(), t.lod_level));
        let op = classify_slot_op(existing_key, sha256, lod_level);
        let handle = match op {
            SlotDeltaOp::Add => portal
                .add_asset_slot(slot_id, encoded_10d, rgba, lod_level)
                .map_err(|e| e.to_string())?,
            SlotDeltaOp::SwapLod => {
                portal
                    .swap_asset_lod(slot_id, encoded_10d, rgba, lod_level)
                    .map_err(|e| e.to_string())?;
                self.slots
                    .get(slot_id)
                    .map(|t| {
                        let mut h = t.handle.clone();
                        h.generation = h.generation.saturating_add(1);
                        h.lod_level = lod_level;
                        h.resident_bytes = encoded_10d.len() as u64;
                        h
                    })
                    .unwrap_or(AssetSlotHandle {
                        slot_id: slot_id.to_string(),
                        generation: 1,
                        vertex_start: 0,
                        vertex_count: 0,
                        index_start: 0,
                        index_count: 0,
                        material_count: 0,
                        resident_bytes: encoded_10d.len() as u64,
                        lod_level,
                    })
            }
            SlotDeltaOp::KeepUnchanged => self.slots[slot_id].handle.clone(),
        };
        let transforms = placements_to_slot_transforms(placements);
        let inst_len = transforms.len();
        if op != SlotDeltaOp::KeepUnchanged || self.slots.get(slot_id).map(|t| t.instance_count) != Some(inst_len) {
            portal
                .set_slot_instances(slot_id, transforms)
                .map_err(|e| e.to_string())?;
        }
        self.slots.insert(
            slot_id.to_string(),
            TrackedSlot {
                sha256: sha256.trim().to_ascii_lowercase(),
                lod_level,
                handle: handle.clone(),
                instance_count: inst_len,
                placements: placements.to_vec(),
            },
        );
        Ok((op, handle))
    }

    pub(in crate::runtime) fn remove_slot(&mut self, portal: &mut QualiaPortal, slot_id: &str) -> bool {
        self.slots.remove(slot_id);
        portal.remove_asset_slot(slot_id)
    }

    pub(in crate::runtime) fn evict_lru_sync(
        &mut self,
        portal: &mut QualiaPortal,
        target_bytes: u64,
    ) -> (u64, usize) {
        let (freed, evicted_ids) = portal.evict_lru_slots_with_ids(target_bytes);
        for id in &evicted_ids {
            self.slots.remove(id);
        }
        (freed, evicted_ids.len())
    }

    pub(in crate::runtime) fn set_instances(
        &mut self,
        portal: &mut QualiaPortal,
        slot_id: &str,
        placements: &[Placement],
    ) -> Result<(), String> {
        let transforms = placements_to_slot_transforms(placements);
        let inst_len = transforms.len();
        portal
            .set_slot_instances(slot_id, transforms)
            .map_err(|e| e.to_string())?;
        if let Some(tracked) = self.slots.get_mut(slot_id) {
            tracked.instance_count = inst_len;
            tracked.placements = placements.to_vec();
        }
        Ok(())
    }

    pub(in crate::runtime) fn build_receipt_value(
        &self,
        portal: &QualiaPortal,
        refused: u64,
        material_pipeline: bool,
    ) -> Value {
        let mut parts = Vec::with_capacity(self.slots.len());
        let mut total_tris = 0u64;
        let mut total_verts = 0u64;
        for (id, t) in &self.slots {
            total_tris = total_tris.saturating_add(u64::from(t.handle.index_count) / 3);
            total_verts = total_verts.saturating_add(u64::from(t.handle.vertex_count));
            parts.push(json!({
                "id": id,
                "generation": t.handle.generation,
                "vertex_start": t.handle.vertex_start,
                "vertex_count": t.handle.vertex_count,
                "first_index": t.handle.index_start,
                "index_count": t.handle.index_count,
                "lod_level": t.lod_level,
                "resident_bytes": t.handle.resident_bytes,
            }));
        }
        let metrics = portal.residency_metrics();
        json!({
            "loader": "QualiaPortal::incremental_slots",
            "uploaded": !self.slots.is_empty(),
            "organs_loaded": self.slots.len() as u64,
            "assets_loaded": self.slots.len() as u64,
            "organs_refused": refused,
            "assets_refused": refused,
            "total_triangles": total_tris,
            "total_vertices": total_verts,
            "material_pipeline": material_pipeline,
            "parts": parts,
            "residency_metrics": {
                "slots_added": metrics.slots_added,
                "slots_swapped": metrics.slots_swapped,
                "slots_evicted": metrics.slots_evicted,
                "active_slots": metrics.active_slots,
                "resident_bytes": metrics.resident_bytes,
                "last_op_bytes_uploaded": metrics.last_op_bytes_uploaded,
            },
        })
    }
}

/// Access the shared thread-local slot tracker for incremental `QualiaPortal` residency.
pub(in crate::runtime) fn with_slot_tracker_mut<R>(
    f: impl FnOnce(&mut SlotResidencyTracker) -> R,
) -> R {
    GLOBAL_SLOT_TRACKER.with(|t| f(&mut t.borrow_mut()))
}

/// Enforce a hard GPU slot byte budget using `QualiaPortal::evict_lru_slots`.
pub(in crate::runtime) fn enforce_slot_byte_budget(
    portal: &mut QualiaPortal,
    max_bytes: u64,
) -> u64 {
    let resident = portal.residency_metrics().resident_bytes;
    if resident > max_bytes {
        portal.evict_lru_slots(resident.saturating_sub(max_bytes))
    } else {
        0
    }
}

/// Apply one incremental catchment batch (evictions, adds, LOD swaps, budget enforcement)
/// without rebuilding unrelated GPU slots or resetting skeletal playback clocks.
pub(super) fn sync_batch_slots(
    portal: &mut QualiaPortal,
    scene_assets: &[Asset],
    evicted_ids: &[String],
    batch: &[super::catchment_fetch::SlotBatchItem],
    max_bytes: u64,
) -> Result<Value, String> {
    let mut refused_count = 0u64;
    let mut slot_errors: Vec<String> = Vec::new();
    let mut mounted_count = 0usize;
    let receipt = with_slot_tracker_mut(|tracker| {
        for ev_id in evicted_ids {
            tracker.remove_slot(portal, ev_id);
        }
        for item in batch {
            let placements = scene_assets
                .iter()
                .find(|a| a.id == item.id)
                .map(|a| a.placements.as_slice())
                .unwrap_or(&[]);
            match tracker.upsert_slot(
                portal,
                &item.id,
                &item.bytes,
                &item.sha256,
                item.colour,
                item.lod_level,
                placements,
            ) {
                Ok(_) => mounted_count += 1,
                Err(msg) => {
                    refused_count = refused_count.saturating_add(1);
                    slot_errors.push(format!("{}: {msg}", item.id));
                }
            }
        }
        let _freed = enforce_slot_byte_budget(portal, max_bytes);
        let pipe_js = portal.shader_pipeline_receipt();
        let material_pipeline = js_sys::JSON::stringify(&pipe_js)
            .ok()
            .and_then(|s| s.as_string())
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .is_some_and(|v| matches!(v["backend"].as_str(), Some("webgpu" | "webgl2")));
        tracker.build_receipt_value(portal, refused_count, material_pipeline)
    });
    if mounted_count > 0 || slot_errors.is_empty() {
        Ok(receipt)
    } else {
        Err(slot_errors.join("; "))
    }
}
