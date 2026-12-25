//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! v1 omit-and-rebuild of the resident GPU set on place change.
//!
//! Ids omitted from the new composed window leave the GPU because
//! `QualiaPortal::load_scene_assets` rebuilds from that window. This is not
//! QualiaDB PR10 `unload_scene_parts`. Fetch of missing members stays
//! `FetchRangeService` whole-entry Range; the host does not reimplement a
//! Range client. No streaming server.

#![allow(dead_code)]

mod eviction;
#[cfg(test)]
mod tests;

pub use eviction::{
    compute_incremental_delta, unreferenced_evicted_textures, DesiredAsset, GpuResidencyLedger,
    LodTransition, ResidencyDelta, ResidencyStats,
};
#[cfg(target_arch = "wasm32")]
pub use eviction::{evict_far_ring_asset_textures, evict_unloaded_textures};

#[cfg(target_arch = "wasm32")]
use super::super::catalog::Catalog;
#[cfg(target_arch = "wasm32")]
use super::selection::LiveSelection;
use std::collections::BTreeSet;

/// v1 GPU unload: omit from the new window and rebuild. Not PR10 scene-part unload.
pub const V1_UNLOAD: &str = "omit-and-rebuild";

const PACKAGES: &str = "/packages/";
const PLACE_VOLUMES: &str = "/data/ewm/places/";
const REALM_VOLUMES: &str = "/data/ewm/realms/";
const INTENTECO: &str = "/intenteco/";
const POIESIS: &str = "/poiesis/";
const REALMS: &str = "/realms/";
const MANIFOLDS: &str = "/manifolds/";

/// Same-origin static members: organs under `/packages/`, `/intenteco/`, `/poiesis/`,
/// `/realms/`, or `/manifolds/`, and place/realm volumes under `/data/ewm/places/`
/// or `/data/ewm/realms/`. Rejects `..`, `//`, and `\`.
pub fn static_member_url(url: &str) -> bool {
    if !url.starts_with('/') || url.starts_with("//") || url.contains("..") || url.contains('\\') {
        return false;
    }
    url.starts_with(PACKAGES)
        || url.starts_with(PLACE_VOLUMES)
        || url.starts_with(REALM_VOLUMES)
        || url.starts_with(INTENTECO)
        || url.starts_with(POIESIS)
        || url.starts_with(REALMS)
        || url.starts_with(MANIFOLDS)
}

/// Resident ids that are absent from the next window. They leave the GPU on rebuild.
pub fn omitted_ids(resident: &[String], next: &[String]) -> Vec<String> {
    let keep: BTreeSet<&str> = next.iter().map(String::as_str).collect();
    resident
        .iter()
        .filter(|id| !keep.contains(id.as_str()))
        .cloned()
        .collect()
}

/// Next-window ids that are not currently resident. Fetch these via FetchRangeService.
pub fn missing_ids(resident: &[String], next: &[String]) -> Vec<String> {
    let have: BTreeSet<&str> = resident.iter().map(String::as_str).collect();
    next.iter()
        .filter(|id| !have.contains(id.as_str()))
        .cloned()
        .collect()
}

/// Abort the in-flight Range GET before composing a new place window.
#[cfg(target_arch = "wasm32")]
pub fn abort_in_flight(controller: Option<&web_sys::AbortController>) {
    if let Some(controller) = controller {
        controller.abort();
    }
}

/// Place-change plan for the integrator: new window, omitted (leave GPU),
/// missing (whole-entry Range). Caller then `prepare_window` + `admit_prepared`
/// so `load_scene_assets` rebuilds the resident set.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug)]
pub struct PlaceChange {
    pub place_id: String,
    pub window: LiveSelection,
    pub omitted: Vec<String>,
    pub missing: Vec<String>,
}

#[cfg(target_arch = "wasm32")]
pub fn plan_place_change(
    catalog: &Catalog,
    place_id: &str,
    target: [f32; 3],
    yaw: f32,
    pitch: f32,
    resident: &[String],
) -> PlaceChange {
    let window = super::selection::compose_window(catalog, place_id, target, yaw, pitch);
    let omitted = omitted_ids(resident, &window.ids);
    let missing = missing_ids(resident, &window.ids);
    PlaceChange {
        place_id: window.place_id.clone(),
        window,
        omitted,
        missing,
    }
}

/// Discrete Level-of-Detail tier for streamed scene assets.
/// `Lod0` is highest detail (nearest camera); `Lod2` is lowest detail (farthest).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LodLevel {
    Lod0 = 0,
    Lod1 = 1,
    Lod2 = 2,
}

impl LodLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lod0 => "lod0",
            Self::Lod1 => "lod1",
            Self::Lod2 => "lod2",
        }
    }

    pub const fn is_higher_detail_than(self, other: Self) -> bool {
        (self as u8) < (other as u8)
    }

    pub const fn is_lower_detail_than(self, other: Self) -> bool {
        (self as u8) > (other as u8)
    }
}

/// GPU residency byte and triangle caps aligned with `runtime::graphics::DeviceTier`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TierBudget {
    pub tier_id: &'static str,
    pub max_bytes: u64,
    pub max_triangles: u64,
}

impl TierBudget {
    /// Desktop WebGPU primary tier: 384 MiB / 650k triangles.
    pub const fn tier_a() -> Self {
        Self {
            tier_id: "tier-a",
            max_bytes: 384 * 1024 * 1024,
            max_triangles: 650_000,
        }
    }

    /// Desktop WebGL2 / Mobile WebGPU tier: 192 MiB / 320k triangles.
    pub const fn tier_b() -> Self {
        Self {
            tier_id: "tier-b",
            max_bytes: 192 * 1024 * 1024,
            max_triangles: 320_000,
        }
    }

    /// Mobile WebGL2 conservative tier: 96 MiB / 150k triangles.
    pub const fn tier_c() -> Self {
        Self {
            tier_id: "tier-c",
            max_bytes: 96 * 1024 * 1024,
            max_triangles: 150_000,
        }
    }

    /// Resolve a `TierBudget` from tier identifiers such as `"tier-a"`, `"TierA"`,
    /// `"tier-b"`, `"TierB"`, `"tier-c"`, or `"TierC"`. Unknown tiers fall back
    /// conservatively to `TierC`.
    pub fn for_tier(tier_id: &str) -> Self {
        let norm = tier_id.trim().to_ascii_lowercase();
        match norm.as_str() {
            "tier-0" | "tier0" | "tier_0" | "0" | "native" | "tier-a" | "tiera" | "tier_a"
            | "a" => Self::tier_a(),
            "tier-b" | "tierb" | "tier_b" | "b" => Self::tier_b(),
            "tier-c" | "tierc" | "tier_c" | "c" | "tier-d" | "tierd" | "tier_d" | "d" => {
                Self::tier_c()
            }
            _ => Self::tier_c(),
        }
    }
}

/// Lightweight post-upload receipt retained in WASM memory after raw `.10d` and PNG/KTX2
/// `Vec<u8>` staging payloads are released following GPU upload (`WP-09`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdmittedAssetReceipt {
    pub sha256: String,
    pub byte_len: usize,
    pub uploaded: bool,
}

impl AdmittedAssetReceipt {
    pub fn uploaded(sha256: impl Into<String>, byte_len: usize) -> Self {
        Self {
            sha256: sha256.into(),
            byte_len,
            uploaded: true,
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl From<&super::super::graphics::TierBudget> for TierBudget {
    fn from(b: &super::super::graphics::TierBudget) -> Self {
        Self {
            tier_id: b.tier_id,
            max_bytes: b.max_gpu_memory_bytes as u64,
            max_triangles: b.max_resident_triangles,
        }
    }
}
