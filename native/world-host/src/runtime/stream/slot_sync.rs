// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Incremental `O(delta)` `QualiaPortal` asset-slot residency adapter (`REQ-RENDER-01`).
//! Uses `add_asset_slot`, `swap_asset_lod`, `remove_asset_slot`, `set_slot_instances`,
//! and `evict_lru_slots` so updating or swapping slot B never re-merges or resets slot A.

#[cfg(target_arch = "wasm32")]
use super::super::instances::Placement;
#[cfg(target_arch = "wasm32")]
use super::super::*;
#[cfg(target_arch = "wasm32")]
use qualia_core_db::render::portal::slot_residency::{AssetSlotHandle, SlotTransform};
#[cfg(target_arch = "wasm32")]
use std::collections::BTreeMap;

/// Action chosen for a single slot during an incremental residency tick.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::runtime) enum SlotDeltaOp {
    Add,
    SwapLod,
    KeepUnchanged,
}

/// Pure delta classification comparing existing `(sha256, lod_level)` against desired.
#[cfg(target_arch = "wasm32")]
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
#[cfg(target_arch = "wasm32")]
pub(in crate::runtime) fn placement_to_slot_transform(p: &Placement) -> SlotTransform {
    SlotTransform {
        translation: [p.translation[0] as f32, p.translation[1] as f32, p.translation[2] as f32],
        rotation: [p.rotation[0] as f32, p.rotation[1] as f32, p.rotation[2] as f32, p.rotation[3] as f32],
        scale: [p.scale[0] as f32, p.scale[1] as f32, p.scale[2] as f32],
    }
}

#[cfg(target_arch = "wasm32")]
fn is_plumb_structure_slot(slot_id: &str) -> bool {
    super::hmc_chunk_streamer::with_hmc_streamer(|s| s.is_plumb_slot(slot_id))
}

/// Build `SlotTransform` slice (identity when uninstanced; upright Y-yaw for plumb buildings/masts).
#[cfg(target_arch = "wasm32")]
pub(in crate::runtime) fn placements_to_slot_transforms_for_slot(slot_id: &str, placements: &[Placement]) -> Vec<SlotTransform> {
    if placements.is_empty() { return vec![SlotTransform::identity()]; }
    let plumb = is_plumb_structure_slot(slot_id);
    placements.iter().map(|p| {
        let mut t = placement_to_slot_transform(p);
        if plumb {
            let [x, y, z, w] = t.rotation;
            let yaw = (2.0 * (w * y + x * z)).atan2(1.0 - 2.0 * (x * x + y * y));
            t.rotation = [0.0, (yaw * 0.5).sin(), 0.0, (yaw * 0.5).cos()];
        }
        t
    }).collect()
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug)]
pub(in crate::runtime) struct TrackedSlot {
    pub sha256: String,
    pub lod_level: u8,
    pub handle: AssetSlotHandle,
    pub instance_count: usize,
    pub placements: Vec<Placement>,
    pub local_aabb: Option<([f32; 3], [f32; 3])>,
}
#[cfg(target_arch = "wasm32")]
fn compute_local_aabb(positions: &[[f32; 3]]) -> Option<([f32; 3], [f32; 3])> {
    let (mut mn, mut mx) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for p in positions {
        if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() { continue; }
        for k in 0..3 { mn[k] = mn[k].min(p[k]); mx[k] = mx[k].max(p[k]); }
    }
    (mn[0].is_finite() && mx[0].is_finite()).then_some((mn, mx))
}

#[cfg(target_arch = "wasm32")]
#[derive(Default)]
pub(in crate::runtime) struct SlotResidencyTracker {
    slots: BTreeMap<String, TrackedSlot>,
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static GLOBAL_SLOT_TRACKER: RefCell<SlotResidencyTracker> =
        RefCell::new(SlotResidencyTracker::default());
}

/// Select the botanical PROSPECT-D preset registered via manifest/catalog metadata.
fn foliage_preset_for_slot(slot_id: &str) -> super::super::terrain_splats::FoliagePresetKind {
    super::hmc_chunk_streamer::with_hmc_streamer(|s| s.foliage_preset_for(slot_id))
}

fn slot_is_non_foliage_part(slot_id: &str) -> bool {
    let l = slot_id.to_ascii_lowercase();
    [
        "rhizosphere", "root", "bark", "trunk", "wood", "stem",
        "soil", "boulder", "cobble", "ironstone", "granite", "rock",
    ]
    .iter()
    .any(|tok| l.contains(tok))
}

pub(crate) fn is_tussock_grass_slot(slot_id: &str) -> bool {
    super::hmc_chunk_streamer::with_hmc_streamer(|s| {
        s.foliage_preset_for(slot_id)
            == super::super::terrain_splats::FoliagePresetKind::TussockGrass
    })
}

#[inline]
fn is_green_dominant_rgb([r, g, b, _]: [f32; 4]) -> bool {
    g > r + 0.03 && g > b + 0.03
}

/// True for warm brown/grey-brown/cream gum bark, dark roots, or red buds/flowers/heartwood.
#[inline]
fn is_bark_or_non_leaf_albedo(c: [f32; 4]) -> bool {
    let [r, g, b, _] = c;
    if is_green_dominant_rgb(c) { return false; }
    (r + 0.005 >= g && g + 0.005 >= b) || (r > g + 0.08 && r > b + 0.08)
}

/// Classify whether one `MaterialRecord` in a flora slot is leaf/canopy/frond/grass foliage
/// (as opposed to bark, trunk, roots, soil, flowers, or opaque neutral base submeshes).
pub(crate) fn is_foliage_material(
    mat: &qualia_core_db::container_10d::MaterialRecord,
    slot_id: &str,
    multi_material: bool,
) -> bool {
    use qualia_core_db::container_10d::OpacityMode;
    if slot_is_non_foliage_part(slot_id) { return false; }
    match mat.opacity_mode {
        OpacityMode::Blend => return false,
        OpacityMode::Mask => return true,
        OpacityMode::Opaque => {}
    }
    if is_green_dominant_rgb(mat.base_color) { return true; }
    if is_bark_or_non_leaf_albedo(mat.base_color) {
        let [r, g, b, _] = mat.base_color;
        // Single-material golden-olive tussocks (e.g. Themeda triandra) are herbaceous foliage.
        return !multi_material && is_tussock_grass_slot(slot_id) && g >= r - 0.05 && g > b + 0.05;
    }
    false
}

/// Apply `SHD-11` PROSPECT-D + SGGX flags strictly onto foliage `MaterialRecord`s so bark,
/// trunks, roots, and non-leaf submeshes stay warm grey-brown/cream opaque surfaces.
pub(crate) fn apply_shd11_foliage_materials(
    materials: &mut [qualia_core_db::container_10d::MaterialRecord],
    slot_id: &str,
) {
    use super::super::terrain_splats::{
        build_foliage_optical_metadata, foliage_scatter::FOLIAGE_COVERAGE_MASK_MODE,
    };
    use qualia_core_db::container_10d::OpacityMode;
    if slot_is_non_foliage_part(slot_id) { return; }
    let opt = build_foliage_optical_metadata(foliage_preset_for_slot(slot_id), 0.18);
    if !opt.is_foliage { return; }
    let multi_material = materials.len() > 1;
    for mat in materials.iter_mut() {
        if !is_foliage_material(mat, slot_id, multi_material) { continue; }
        mat.wind_animated = opt.wind_sway_enabled;
        mat.double_sided = true;
        if opt.coverage_mode == FOLIAGE_COVERAGE_MASK_MODE {
            let tex_hydrated = mat.base_color_texture != [0; 32]
                && crate::runtime::textures::is_texture_resident(&mat.base_color_texture);
            if !tex_hydrated {
                if mat.opacity_mode == OpacityMode::Mask && mat.alpha_cutoff <= 0.01 {
                    mat.alpha_cutoff = opt.alpha_cutoff;
                }
                #[cfg(target_arch = "wasm32")]
                web_sys::console::warn_1(&wasm_bindgen::JsValue::from_str(&format!(
                    "SHD-11 foliage mask texture not yet resident for slot '{slot_id}'; keeping OpacityMode::Mask"
                )));
            } else {
                mat.opacity_mode = OpacityMode::Mask;
                if mat.alpha_cutoff <= 0.01 { mat.alpha_cutoff = opt.alpha_cutoff; }
                mat.multiply_vertex_color = false; mat.base_color = [1.0; 4];
            }
        }
        mat.subsurface_weight = mat.subsurface_weight.max(opt.translucency_gain);
        // 6-band spectral layout: [1]=Blue, [2]=Green, [3]=Red.
        mat.subsurface_radius_rgb = [
            opt.prospect_d_trans_6band[3].max(0.14),
            opt.prospect_d_trans_6band[2].max(0.32),
            opt.prospect_d_trans_6band[1].max(0.08),
        ];
        mat.sheen_color = [
            opt.prospect_d_refl_6band[3].clamp(0.08, 0.35),
            opt.prospect_d_refl_6band[2].clamp(0.12, 0.42),
            opt.prospect_d_refl_6band[1].clamp(0.06, 0.28),
        ];
        mat.sheen_roughness = opt.sggx_sigma_roughness[1].clamp(0.35, 0.78);
    }
}

/// True only for slots that are permitted to carry live `SKL2` / `skin_morph` deformation.
/// Flora and rigid/static vehicles, trailers, buildings, and props must never animate via `SKL2`.
pub(crate) fn slot_allows_live_skl2(slot_id: &str, is_flora: bool) -> bool {
    if is_flora {
        return false;
    }
    let l = slot_id.to_ascii_lowercase();
    const STATIC_OR_RIGID_TOKENS: &[&str] = &[
        "camper",
        "passat",
        "station-wagon",
        "jayco",
        "solar-array",
        "observatory",
        "canopy",
        "tidal-vessel",
        "footbridge",
        "shed",
        "hall",
        "tent",
        "starlink",
        "truck",
        "cab-chassis",
    ];
    !STATIC_OR_RIGID_TOKENS.iter().any(|tok| l.contains(tok))
}

/// True when `skin_morph` carries valid, finite, non-negative, normalized weights and joints.
#[cfg(target_arch = "wasm32")]
pub(in crate::runtime) fn has_valid_skin_weights(
    skin_morph: &[qualia_core_db::render::skeletal::GpuSkinMorphVertex],
) -> bool {
    let mut any_weighted = false;
    for v in skin_morph {
        let mut sum = 0.0_f32;
        for (&w, &j) in v.weights.iter().zip(v.joints.iter()) {
            if !w.is_finite() || w < 0.0 || j >= 4096 { return false; }
            sum += w;
        }
        if sum > 1.0e-5 {
            if (sum - 1.0).abs() > 0.25 { return false; }
            any_weighted = true;
        }
    }
    any_weighted
}

#[cfg(target_arch = "wasm32")]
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

    pub(in crate::runtime) fn local_aabbs(&self) -> BTreeMap<String, ([f32; 3], [f32; 3])> {
        self.slots.iter().filter_map(|(id, t)| t.local_aabb.map(|b| (id.clone(), b))).collect()
    }
    pub(in crate::runtime) fn slot_ids_and_lods(&self) -> BTreeMap<String, u8> {
        self.slots.iter().map(|(id, t)| (id.clone(), t.lod_level)).collect()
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
        self.upsert_slot_with_foliage(portal, slot_id, encoded_10d, sha256, rgba, lod_level, placements, false)
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::runtime) fn upsert_slot_with_foliage(
        &mut self,
        portal: &mut QualiaPortal,
        slot_id: &str,
        encoded_10d: &[u8],
        sha256: &str,
        rgba: [f32; 4],
        lod_level: u8,
        placements: &[Placement],
        is_flora: bool,
    ) -> Result<(SlotDeltaOp, AssetSlotHandle), String> {
        let existing_key = self.slots.get(slot_id).map(|t| (t.sha256.as_str(), t.lod_level));
        let op = classify_slot_op(existing_key, sha256, lod_level);
        let (handle, local_aabb) = match op {
            SlotDeltaOp::KeepUnchanged => (self.slots[slot_id].handle.clone(), self.slots[slot_id].local_aabb),
            SlotDeltaOp::Add | SlotDeltaOp::SwapLod => {
                let mut raw = encoded_10d.to_vec();
                let mut mesh = qualia_core_db::render::portal::slot_residency::decode_10d_to_slot_mesh(&mut raw, rgba, lod_level)
                    .map_err(|e| e.to_string())?;
                super::slot_sync_materials::apply_txvr_alpha_cutoffs(&mut mesh.materials, encoded_10d);
                super::slot_sync_materials::condition_slot_mesh_materials(&mut mesh, slot_id, is_flora);
                if !slot_allows_live_skl2(slot_id, is_flora) {
                    mesh.skl2_payload = None;
                    mesh.skin_morph.clear();
                }
                let has_valid_skl1 = mesh.skl2_payload.is_none() && !mesh.skin_morph.is_empty() && has_valid_skin_weights(&mesh.skin_morph);
                if mesh.skl2_payload.is_none() && !mesh.skin_morph.is_empty() && !has_valid_skl1 {
                    mesh.skin_morph.fill(qualia_core_db::render::skeletal::GpuSkinMorphVertex::static_neutral());
                }
                let aabb = compute_local_aabb(&mesh.positions);
                let handle = portal.add_mesh_slot(slot_id, mesh).map_err(|e| e.to_string())?;
                super::hmc_chunk_streamer::with_hmc_streamer_mut(|s| {
                    s.record_10d_slot_admitted(slot_id, encoded_10d, op == SlotDeltaOp::Add, has_valid_skl1);
                });
                (handle, aabb)
            }
        };
        let transforms = slot_transforms_for_regime(slot_id, placements);
        let inst_len = transforms.len();
        if op != SlotDeltaOp::KeepUnchanged || self.slots.get(slot_id).map(|t| t.instance_count) != Some(inst_len) {
            portal.set_slot_instances(slot_id, transforms).map_err(|e| e.to_string())?;
        }
        self.slots.insert(slot_id.to_string(), TrackedSlot {
            sha256: sha256.trim().to_ascii_lowercase(), lod_level, handle: handle.clone(),
            instance_count: inst_len, placements: placements.to_vec(), local_aabb,
        });
        Ok((op, handle))
    }

    pub(in crate::runtime) fn remove_slot(&mut self, portal: &mut QualiaPortal, slot_id: &str) -> bool {
        let removed_tracked = self.slots.remove(slot_id).is_some();
        if removed_tracked {
            super::hmc_chunk_streamer::with_hmc_streamer_mut(|s| s.record_slot_id_evicted(slot_id));
        }
        portal.remove_asset_slot(slot_id)
    }

    pub(in crate::runtime) fn evict_lru_sync(
        &mut self,
        portal: &mut QualiaPortal,
        target_bytes: u64,
    ) -> (u64, usize) {
        let (freed, evicted_ids) = portal.evict_lru_slots_with_ids(target_bytes);
        super::hmc_chunk_streamer::with_hmc_streamer_mut(|s| {
            for id in &evicted_ids {
                if self.slots.remove(id).is_some() {
                    s.record_slot_id_evicted(id);
                }
            }
        });
        (freed, evicted_ids.len())
    }

    pub(in crate::runtime) fn set_instances(
        &mut self,
        portal: &mut QualiaPortal,
        slot_id: &str,
        placements: &[Placement],
    ) -> Result<(), String> {
        let transforms = slot_transforms_for_regime(slot_id, placements);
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

    /// Remove all tracked slot IDs from the residency tracker and return them for GPU removal.
    #[cfg(target_arch = "wasm32")]
    pub(in crate::runtime) fn drain_all_slot_ids(&mut self) -> Vec<String> {
        let ids: Vec<String> = self.slots.keys().cloned().collect();
        self.slots.clear();
        if !ids.is_empty() {
            super::hmc_chunk_streamer::with_hmc_streamer_mut(|s| {
                for id in &ids {
                    s.record_slot_id_evicted(id);
                }
            });
        }
        ids
    }
}

/// Access the shared thread-local slot tracker for incremental `QualiaPortal` residency.
#[cfg(target_arch = "wasm32")]
pub(in crate::runtime) fn with_slot_tracker_mut<R>(
    f: impl FnOnce(&mut SlotResidencyTracker) -> R,
) -> R {
    GLOBAL_SLOT_TRACKER.with(|t| f(&mut t.borrow_mut()))
}

/// Enforce a hard GPU slot byte budget using `QualiaPortal::evict_lru_slots`.
#[cfg(target_arch = "wasm32")]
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
#[cfg(target_arch = "wasm32")]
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
            match tracker.upsert_slot_with_foliage(
                portal,
                &item.id,
                &item.bytes,
                &item.sha256,
                item.colour,
                item.lod_level,
                placements,
                item.is_flora,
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

#[cfg(target_arch = "wasm32")]
fn slot_transforms_for_regime(id: &str, p: &[Placement]) -> Vec<SlotTransform> {
    if super::super::locomotion::current_regime() != super::super::ocs_frames::ScaleRegime::LocalEnu && !super::super::instances::is_visible_in_non_local_regime(id) {
        return Vec::new();
    }
    placements_to_slot_transforms_for_slot(id, p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_allows_live_skl2_rejects_flora_and_rigid_or_static_assets() {
        assert!(!slot_allows_live_skl2("macropus-giganteus", true));
        for rigid in [
            "vintage-windup-camper-1980s",
            "car-passat-b7--alloy",
            "station-wagon-field-car",
            "jayco-swan-1986",
            "solar-array-three--panel",
            "observatory--dome",
            "canopy--roof",
            "tidal-vessel--hull",
            "cotter-footbridge",
            "storage-shed",
            "community-hall",
            "dome-tent",
            "starlink-mini--dish-front",
            "service-truck",
            "cab-chassis-rig",
        ] {
            assert!(
                !slot_allows_live_skl2(rigid, false),
                "expected SKL2 disabled for rigid/static slot '{rigid}'"
            );
        }
        assert!(slot_allows_live_skl2("macropus-giganteus", false));
        assert!(slot_allows_live_skl2("anas-superciliosa", false));
        assert!(slot_allows_live_skl2("field-studio-operator-shirt", false));
    }

    #[test]
    fn apply_shd11_foliage_preserves_mask_mode_when_texture_not_resident() {
        let mut mat = qualia_core_db::container_10d::MaterialRecord::legacy_default();
        mat.opacity_mode = qualia_core_db::container_10d::OpacityMode::Mask;
        mat.alpha_cutoff = 0.0;
        mat.base_color_texture = [0xAA; 32];
        apply_shd11_foliage_materials(std::slice::from_mut(&mut mat), "eucalyptus-camaldulensis");
        assert_eq!(mat.opacity_mode, qualia_core_db::container_10d::OpacityMode::Mask);
        assert!(mat.alpha_cutoff > 0.01);
    }
}
