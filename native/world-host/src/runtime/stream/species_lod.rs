// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Cartridge-backed catchment terrain & road descriptors, legacy-replacement filters,
//! species LOD selection, and multi-ring distance partitioning.

use super::super::catalog::{SpeciesCatalogEntry, SpeciesLodAsset};
use super::super::instances::Placement;
use super::{
    selection, CATCHMENT_TERRAIN_LOD0_ID, CATCHMENT_TERRAIN_LOD1_ID,
    CATCHMENT_WATER_ID, TIER_B_HERO_LOD0_MAX_BYTES,
};
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) const DEFAULT_TERRAIN_LOD0_URL: &str =
    "/intenteco/cotter-bend-terrain/dist/variants/36eb093902204d18ac5ac3265f84979267e53e4c3d6b3558cee8bffc1c7b1570.10d";
pub(super) const DEFAULT_TERRAIN_LOD0_BYTES: u64 = 7_384_576;
pub(super) const DEFAULT_TERRAIN_LOD0_TRIS: u64 = 115_200;

pub(super) const DEFAULT_TERRAIN_LOD1_URL: &str =
    "/intenteco/cotter-bend-terrain/dist/variants/c8763c4ac810687910592252a2a0a71b767c2a6c6e7b5f1bd4ca0eab6d1abd99.10d";
pub(super) const DEFAULT_TERRAIN_LOD1_BYTES: u64 = 1_861_184;
pub(super) const DEFAULT_TERRAIN_LOD1_TRIS: u64 = 28_800;

pub(super) const DEFAULT_ROADS_URL: &str =
    "/intenteco/cotter-bend-terrain/dist/variants/cotter-bend-roads.10d";
pub(super) const DEFAULT_ROADS_SHA256: &str =
    "627ad8f6a20b3e4661bbdda76530df081df02fc42a22880ab019323a15d03d1f";
pub(super) const DEFAULT_ROADS_BYTES: u64 = 208_640;
pub(super) const DEFAULT_ROADS_TRIS: u64 = 8_400;

pub(super) const DEFAULT_WATER_URL: &str =
    "/intenteco/cotter-bend-river/dist/variants/catchment-600m-water.10d";
pub(super) const DEFAULT_WATER_BYTES: u64 = 352_728;
pub(super) const DEFAULT_WATER_TRIS: u64 = 4_640;

pub(super) const CARTRIDGE_TERRAIN_LOD0_ID: &str = "cotter-terrain-lod0";
pub(super) const CARTRIDGE_TERRAIN_LOD1_ID: &str = "cotter-terrain-lod1";
pub(super) const CARTRIDGE_ROADS_ID: &str = "cotter-roads";
pub(super) const CARTRIDGE_WATER_ID: &str = "cotter-water";
pub const CATCHMENT_ROADS_ID: &str = "cotter-bend-roads";

pub(super) fn resolve_cartridge_terrain_asset(
    cartridge_id: &str,
    legacy_id: &str,
    default_url: &str,
    default_bytes: u64,
    default_tris: u64,
) -> (String, String, u64, u64) {
    if let Some(asset) = crate::runtime::cartridge_asset(cartridge_id)
        .or_else(|| crate::runtime::cartridge_asset(legacy_id))
    {
        let url = if asset.url.trim().is_empty() { default_url.to_string() } else { asset.url };
        let bytes = if asset.bytes > 0 { asset.bytes } else { default_bytes };
        let tris = if asset.triangles > 0 { asset.triangles } else { default_tris };
        (url, asset.sha256, bytes, tris)
    } else {
        (default_url.to_string(), String::new(), default_bytes, default_tris)
    }
}

#[derive(Clone, Debug)]
pub struct CatchmentTerrainSpec {
    pub lod0_url: String,
    pub lod0_sha256: String,
    pub lod0_bytes: u64,
    pub lod0_triangles: u64,
    pub lod1_url: String,
    pub lod1_sha256: String,
    pub lod1_bytes: u64,
    pub lod1_triangles: u64,
    pub roads_url: String,
    pub roads_sha256: String,
    pub roads_bytes: u64,
    pub roads_triangles: u64,
    pub water_url: String,
    pub water_sha256: String,
}

impl Default for CatchmentTerrainSpec {
    fn default() -> Self {
        let (lod0_url, lod0_sha256, lod0_bytes, lod0_triangles) = resolve_cartridge_terrain_asset(
            CARTRIDGE_TERRAIN_LOD0_ID, CATCHMENT_TERRAIN_LOD0_ID,
            DEFAULT_TERRAIN_LOD0_URL, DEFAULT_TERRAIN_LOD0_BYTES, DEFAULT_TERRAIN_LOD0_TRIS,
        );
        let (lod1_url, lod1_sha256, lod1_bytes, lod1_triangles) = resolve_cartridge_terrain_asset(
            CARTRIDGE_TERRAIN_LOD1_ID, CATCHMENT_TERRAIN_LOD1_ID,
            DEFAULT_TERRAIN_LOD1_URL, DEFAULT_TERRAIN_LOD1_BYTES, DEFAULT_TERRAIN_LOD1_TRIS,
        );
        let (roads_url, roads_sha_raw, roads_bytes, roads_triangles) = resolve_cartridge_terrain_asset(
            CARTRIDGE_ROADS_ID, CATCHMENT_ROADS_ID,
            DEFAULT_ROADS_URL, DEFAULT_ROADS_BYTES, DEFAULT_ROADS_TRIS,
        );
        let roads_sha256 = if roads_sha_raw.trim().is_empty() {
            DEFAULT_ROADS_SHA256.to_string()
        } else {
            roads_sha_raw
        };
        let (water_url, water_sha256, _, _) = resolve_cartridge_terrain_asset(
            CARTRIDGE_WATER_ID, CATCHMENT_WATER_ID,
            DEFAULT_WATER_URL, DEFAULT_WATER_BYTES, DEFAULT_WATER_TRIS,
        );
        Self {
            lod0_url, lod0_sha256, lod0_bytes, lod0_triangles,
            lod1_url, lod1_sha256, lod1_bytes, lod1_triangles,
            roads_url, roads_sha256, roads_bytes, roads_triangles,
            water_url, water_sha256,
        }
    }
}

/// Return `(slot_id, url, sha256, bytes, triangles)` when `cotter-bend-roads.10d` is configured
/// with a non-empty URL and verified SHA-256 digest so `catchment_plan` schedules & mounts it.
pub fn select_catchment_roads_for_spec(
    spec: &CatchmentTerrainSpec,
) -> Option<(&'static str, &str, &str, u64, u64)> {
    let url = spec.roads_url.trim();
    let sha = spec.roads_sha256.trim();
    if url.is_empty() || sha.is_empty() {
        return None;
    }
    Some((CATCHMENT_ROADS_ID, url, sha, spec.roads_bytes, spec.roads_triangles))
}

/// Re-ground a placement onto the active rendered DEM elevation so vertical gap stays `<= 0.02 m`.
pub fn reground_placement_to_dem(mut placement: Placement, dem_height_m: f64) -> Placement {
    if dem_height_m.is_finite() && (placement.translation[1] - dem_height_m).abs() > 0.02 {
        placement.translation[1] = dem_height_m;
    }
    placement
}

/// Use full 115,200-triangle GIS DEM (`lod0`) strictly on discrete desktop/workstation WebGPU
/// (`TierA`) and use compact 28,800-triangle `lod1` (`1.86 MiB`) on integrated laptop GPUs,
/// desktop WebGL2, and mobile (`TierB` and `TierC`).
pub fn select_catchment_terrain_for_tier<'a>(
    tier_id: &str,
    spec: &'a CatchmentTerrainSpec,
) -> (&'static str, &'static str, &'a str, &'a str, u64, u64) {
    let norm = tier_id.trim().to_ascii_lowercase();
    if !matches!(norm.as_str(), "tier-a" | "tiera" | "tier_a" | "a") {
        (
            CATCHMENT_TERRAIN_LOD1_ID,
            "lod1",
            spec.lod1_url.as_str(),
            spec.lod1_sha256.as_str(),
            spec.lod1_bytes,
            spec.lod1_triangles,
        )
    } else {
        (
            CATCHMENT_TERRAIN_LOD0_ID,
            "lod0",
            spec.lod0_url.as_str(),
            spec.lod0_sha256.as_str(),
            spec.lod0_bytes,
            spec.lod0_triangles,
        )
    }
}

/// Returns `true` for legacy 200 m terrain (`habitat-terrain`) and generic
/// white-trunk prototype trees (`lush-lush-near-*`, `lush-lush-mid-*`,
/// `prototype-eucalyptus-lush-*`, `eucalyptus--*`, `eucalyptus-far--*`) that
/// are superseded once the upgraded 600 m catchment terrain (`terrain-v2`) and
/// live `intenteco` species cohort are admitted.
pub fn is_legacy_replaced_by_catchment(id: &str) -> bool {
    id == "habitat-terrain"
        || id == "canberra-reference-terrain"
        || id == "lush-casuarina-cunninghamiana"
        || id == "prototype-eucalyptus-lush-near"
        || id == "prototype-eucalyptus-lush-mid"
        || id.starts_with("prototype-")
        || id.starts_with("riparian-gum-")
        || id.starts_with("understorey-shrub-")
        || id.starts_with("lush-lush-near")
        || id.starts_with("lush-lush-mid")
        || id.starts_with("eucalyptus--")
        || id.starts_with("eucalyptus-far--")
}

/// Preserve all campsite clearing exhibits (Passat, Jayco camper, solar arrays,
/// Starlink, dome, tidal vessel, signage, footbridge, operator) and active place
/// assets while omitting legacy `habitat-terrain` and generic white-trunk trees
/// once the upgraded 600 m catchment terrain and `intenteco` species are mounted.
pub fn filter_base_ids_for_catchment(base_ids: &[String]) -> Vec<String> {
    base_ids
        .iter()
        .filter(|id| !is_legacy_replaced_by_catchment(id.as_str()))
        .cloned()
        .collect()
}

/// Build a [`SpeciesLodAsset`] descriptor for the species' canonical root `dist/<slug>.10d`
/// (`canonicalUrl` / `canonicalSha256`), which carries full PBR leaf texture bindings
/// (`foliage-albedo.png`, `foliage-normal.png`, `foliage-orm.png`) in `MAT` (`FOL-01`, `WP-03`).
pub fn canonical_species_lod_asset(species: &SpeciesCatalogEntry) -> Option<SpeciesLodAsset> {
    if species.url.trim().is_empty() || !super::super::admission::is_valid_sha256_hex(&species.sha256)
    {
        return None;
    }
    Some(SpeciesLodAsset {
        tier: "lod0".into(),
        distance_band: "near".into(),
        url: species.url.clone(),
        remote_url: species.remote_url.clone(),
        sha256: species.sha256.clone(),
        bytes: species.bytes,
        triangles: species.triangles,
        vertices: species.vertices,
        aabb: species.aabb.clone(),
    })
}

/// Compute `effective_lod = max_index(device_lod_floor, distance_lod(distance_m))` for a
/// species (`Quality = min(DeviceCeiling, ScreenSpaceDemand)`, `WP-03`, `WP-07`):
/// - `TierA` (`device_lod_floor = 0`): `< 38 m -> Lod0`, `38..=110 m -> Lod1`, `> 110 m -> Lod2`.
/// - `TierB` (`device_lod_floor = 0` for hero `< 20 m` flora if `canonical_bytes <= 4 MiB`,
///   otherwise `Lod1`): `< 20 m -> Lod0`, `20..=75 m -> Lod1`, `> 75 m -> Lod2`.
/// - `TierC` / Mobile / WebGL2 (`device_lod_floor = 1`): `< 25 m -> Lod1`, `>= 25 m -> Lod2`.
pub fn select_species_effective_lod(
    species: &SpeciesCatalogEntry,
    distance_m: f32,
    prev_lod: Option<selection::LodLevel>,
    tier_id: &str,
    rhizosphere_active: bool,
) -> selection::LodLevel {
    let tier_norm = tier_id.trim().to_ascii_lowercase();
    let is_tier_b = matches!(tier_norm.as_str(), "tier-b" | "tierb" | "tier_b" | "b");
    let hero_within_tier_b_budget = species.bytes == 0 || species.bytes <= TIER_B_HERO_LOD0_MAX_BYTES;
    let floor = if rhizosphere_active || (is_tier_b && !hero_within_tier_b_budget) {
        selection::LodLevel::Lod1
    } else {
        selection::device_lod_floor_for_tier(tier_id, rhizosphere_active)
    };
    selection::select_lod_with_device_floor(
        distance_m,
        prev_lod,
        tier_id,
        floor,
        rhizosphere_active,
    )
}

/// Choose the concrete [`SpeciesLodAsset`] for a species given the continuous
/// `Distance x Device-Ceiling` [`selection::LodLevel`] and Rhizosphere X-Ray state (`FOL-01`, `WP-03`).
pub fn select_species_lod_asset(
    species: &SpeciesCatalogEntry,
    target_lod: selection::LodLevel,
    rhizosphere_active: bool,
) -> Option<SpeciesLodAsset> {
    let empty_excluded = BTreeSet::new();
    select_species_lod_asset_excluding(species, target_lod, rhizosphere_active, &empty_excluded)
}

/// Returns `true` for tall woody canopy trees and tree-ferns (`height >= 4 m`).
pub fn is_tall_canopy_tree(species: &SpeciesCatalogEntry) -> bool {
    if !species.kingdom.eq_ignore_ascii_case("flora") {
        return false;
    }
    if let Some(ref aabb) = species.aabb {
        let h = aabb.max[1];
        if h >= 4.0 {
            return true;
        }
        if h > 0.0 && h < 4.0 {
            return false;
        }
    }
    if let Some(ref ag) = species.aboveground_lod1 {
        if let Some(ref ag_aabb) = ag.aabb {
            return ag_aabb.max[1] >= 4.0;
        }
        if ag.bytes >= 1_000_000 {
            return true;
        }
    }
    let s = species.slug.as_str();
    s.starts_with("eucalyptus-")
        || s.starts_with("acacia-")
        || s.starts_with("banksia-")
        || s.starts_with("casuarina-")
        || s.starts_with("dicksonia-")
}

/// Screen-space prominence priority bonus (metres) so `15–37 m` tall canopy trees and
/// `0.7–2 m` riparian tussocks/shrubs frame the woodland skyline in Wave 1 ahead of
/// `< 0.3 m` groundcover herbs at similar radial distance.
pub(super) fn species_visual_rank_bonus_m(species: &SpeciesCatalogEntry) -> f32 {
    if is_tall_canopy_tree(species) {
        26.0
    } else if species.aabb.as_ref().is_some_and(|b| b.max[1] >= 0.65) {
        8.0
    } else {
        0.0
    }
}

pub fn select_species_lod_asset_excluding(
    species: &SpeciesCatalogEntry,
    target_lod: selection::LodLevel,
    _rhizosphere_active: bool,
    excluded_shas: &BTreeSet<String>,
) -> Option<SpeciesLodAsset> {
    let canonical = canonical_species_lod_asset(species);
    let candidates: [Option<SpeciesLodAsset>; 5] = match target_lod {
        selection::LodLevel::Lod0 => [
            canonical,
            species.lod0.clone(),
            species.aboveground_lod1.clone(),
            species.lod1.clone(),
            species.lod2.clone(),
        ],
        selection::LodLevel::Lod1 => [
            species.aboveground_lod1.clone(),
            species.lod1.clone(),
            canonical,
            species.lod0.clone(),
            species.lod2.clone(),
        ],
        selection::LodLevel::Lod2 => [
            species.lod2.clone(),
            species.lod1.clone(),
            species.aboveground_lod1.clone(),
            canonical,
            species.lod0.clone(),
        ],
    };
    candidates
        .into_iter()
        .flatten()
        .find(|cand| !cand.url.is_empty() && !excluded_shas.contains(&cand.sha256))
}

/// Far-ring `Lod2` cutoff distance (metres) for concurrent multi-LOD flora partitioning (`WP-45`).
pub fn far_lod2_partition_cutoff_m(tier_id: &str) -> f32 {
    match tier_id.trim().to_ascii_lowercase().as_str() {
        "tier-a" | "tiera" | "tier_a" | "a" => 110.0,
        "tier-b" | "tierb" | "tier_b" | "b" => 75.0,
        _ => 25.0,
    }
}

/// Partition a flora species' placements into disjoint `(near_mid_ring, far_lod2_ring)` sets (`WP-45`).
pub fn partition_species_distance_rings(
    cam_target: [f32; 3],
    placements: &[Placement],
    tier_id: &str,
) -> (Vec<Placement>, Vec<Placement>) {
    if placements.len() < 2 {
        return (placements.to_vec(), Vec::new());
    }
    let cutoff_m = far_lod2_partition_cutoff_m(tier_id);
    let cutoff_sq = cutoff_m * cutoff_m;
    let mut near_mid = Vec::new();
    let mut far_lod2 = Vec::new();
    for p in placements {
        let dx = p.translation[0] as f32 - cam_target[0];
        let dy = p.translation[1] as f32 - cam_target[1];
        let dz = p.translation[2] as f32 - cam_target[2];
        if dx * dx + dy * dy + dz * dz <= cutoff_sq {
            near_mid.push(p.clone());
        } else {
            far_lod2.push(p.clone());
        }
    }
    if near_mid.is_empty() || far_lod2.is_empty() {
        (placements.to_vec(), Vec::new())
    } else {
        (near_mid, far_lod2)
    }
}

/// Candidate `.10d` URLs for subterranean rhizosphere root-system streaming (`WP-48`).
pub fn candidate_rhizosphere_urls(species: &SpeciesCatalogEntry) -> Vec<String> {
    let mut urls = Vec::new();
    if let Some(ref rhizo) = species.rhizosphere {
        if !rhizo.url.trim().is_empty() {
            urls.push(rhizo.url.trim().to_string());
        }
    }
    if species.kingdom.eq_ignore_ascii_case("flora") && !species.slug.trim().is_empty() {
        let slug = species.slug.trim();
        for cand in [
            format!("/intenteco/{slug}/dist/lods/{slug}-rhizosphere.10d"),
            format!("/intenteco/{slug}/dist/{slug}-rhizosphere.10d"),
            format!("/intenteco/{slug}/dist/rhizosphere.10d"),
        ] {
            if !urls.iter().any(|u| u == &cand) {
                urls.push(cand);
            }
        }
    }
    urls
}

pub(super) fn species_tint(_kingdom: &str, rhizosphere: bool) -> [f32; 4] {
    if rhizosphere {
        [0.42, 0.88, 0.72, 1.0]
    } else {
        [1.0, 1.0, 1.0, 1.0]
    }
}

pub(in crate::runtime) fn upload_has_catchment_terrain(upload: &Value) -> bool {
    upload
        .get("parts")
        .and_then(Value::as_array)
        .map(|parts| {
            parts.iter().any(|p| {
                let id = p.get("id").and_then(Value::as_str).unwrap_or("");
                id == CATCHMENT_TERRAIN_LOD0_ID || id == CATCHMENT_TERRAIN_LOD1_ID
            })
        })
        .unwrap_or(false)
}

pub(super) fn min_distance_to_placements(origin: [f32; 3], placements: &[Placement]) -> f32 {
    let mut best = f32::INFINITY;
    for p in placements {
        let dx = p.translation[0] as f32 - origin[0];
        let dy = p.translation[1] as f32 - origin[1];
        let dz = p.translation[2] as f32 - origin[2];
        let d = (dx * dx + dy * dy + dz * dz).sqrt();
        if d < best {
            best = d;
        }
    }
    if best.is_finite() {
        best
    } else {
        150.0
    }
}

/// Compact GPU per-instance transform/semantic record byte size (`GpuInstanceRecord` ABI stride).
pub const INSTANCE_RECORD_COST_BYTES: u64 = 96;

/// Hardware upper bound on simultaneous instanced placements per scene upload.
pub const MAX_SCENE_GPU_INSTANCES: usize = 10_000;

/// Prototype-scoped GPU submission cost (`SPC-04`): unique prototype mesh triangles are charged
/// ONCE per prototype, plus compact per-instance struct overhead — NEVER `proto_tris * instance_count`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PrototypeBudgetCost {
    pub unique_prototype_triangles: u64,
    pub instance_count: usize,
    pub instance_struct_bytes: u64,
    pub effective_budget_units: u64,
}

/// Compute prototype-scoped GPU budget cost (`SPC-04`):
/// - Unique prototype mesh geometry is charged ONCE when `instance_count > 0`;
/// - Additional hardware instances add ONLY compact per-instance struct cost (`96 B` / `1` unit each),
///   preventing high-detail eucalyptus prototypes from collapsing to 3 trees.
#[must_use]
pub const fn compute_prototype_scoped_budget(
    proto_triangles: u64,
    instance_count: usize,
) -> PrototypeBudgetCost {
    if instance_count == 0 {
        return PrototypeBudgetCost {
            unique_prototype_triangles: 0,
            instance_count: 0,
            instance_struct_bytes: 0,
            effective_budget_units: 0,
        };
    }
    let inst_u64 = instance_count as u64;
    PrototypeBudgetCost {
        unique_prototype_triangles: proto_triangles,
        instance_count,
        instance_struct_bytes: inst_u64.saturating_mul(INSTANCE_RECORD_COST_BYTES),
        effective_budget_units: proto_triangles.saturating_add(inst_u64),
    }
}

/// Maximum total instanced placements admitted per frame by hardware tier (`SPC-04`, `REQ-RENDER-03`).
#[must_use]
pub fn max_instances_for_tier(tier_id: &str) -> usize {
    match tier_id.trim().to_ascii_lowercase().as_str() {
        "tier-a" | "tiera" | "tier_a" | "a" => MAX_SCENE_GPU_INSTANCES,
        "tier-b" | "tierb" | "tier_b" | "b" => 6_000,
        _ => 3_000,
    }
}
