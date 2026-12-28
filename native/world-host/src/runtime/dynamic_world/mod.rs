//! Dynamic Open-World Runtime: Runtime `.hmc` (QBDL) & `.10d` Asset Admission,
//! Native `.q42` RDF/Logic Decoding, `.vibe` VibeScript (`PoetSnapshot`) Pack Execution,
//! and Consented Social-Graph Multi-World Contributions (`OW-15`–`OW-18`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Zero hardcoded stories, vehicles, or missions live in this module. All narratives,
//! jobs, missions, tasks, budgets, and multi-participant world contributions are loaded
//! dynamically from `.q42`, `.vibe`, `.10d`, and `.hmc` containers with cryptographic
//! SHA-256 verification, per-contributor resource caps, and paraconsistent proposal retention.

#![allow(dead_code)]

pub(crate) mod cdn;
mod contribution;
mod host;
#[cfg(feature = "qualia-runtime")]
mod loader_mesh;
#[cfg(feature = "qualia-runtime")]
mod loader_pack;
mod social;
#[cfg(test)]
mod tests;
mod types;

#[cfg(not(target_arch = "wasm32"))]
pub use cdn::{expand_dynamic_asset_candidates, normalize_dynamic_cdn_origin};
pub use contribution::{sha256_hex, WorldContribution};
#[cfg(not(target_arch = "wasm32"))]
pub use contribution::{
    is_valid_sha256_hex, verify_container_bytes, ContributionArtifactRef, ContributionArtifacts,
    ContributionBudgetClaim, ContributionMeshPlacement, ContributionProvenance,
    ContributorIdentity, StewardshipMeta,
};
pub use host::DynamicWorldHost;
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[allow(unused_imports)]
pub(super) use loader_mesh::{
    fetch_and_mount_dynamic_mesh, hydrate_encoded_textures_time_sliced, mount_10d_into_world,
    mount_10d_into_world_batched,
};
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
#[allow(unused_imports)]
pub(super) use loader_pack::{
    extract_10d_payload_from_bytes, fetch_and_mount_pack, js_assets_contains_id,
    next_animation_frame, publish_dynamic_world_receipt,
};
#[cfg(any(
    all(target_arch = "wasm32", feature = "qualia-runtime"),
    all(not(target_arch = "wasm32"), feature = "qualia-runtime", not(test))
))]
#[allow(unused_imports)]
pub(super) use loader_pack::resident_has_id;
#[cfg(not(target_arch = "wasm32"))]
pub use social::SocialContributionRegistry;
pub use types::{DynamicAssetRecord, DynamicContainerKind};
#[cfg(not(target_arch = "wasm32"))]
pub use types::{
    CommonsUsageContext, LoadedQ42Receipt, LoadedVibeReceipt, ManifoldCredentialProofKind,
    ParaconsistentStewardLens, PermissiveCommonsContractSummary, DYNAMIC_WORLD_RECEIPT_SCHEMA,
    MAGIC_10D, MAGIC_Q42, MAGIC_QBDL_HMC, MAX_CONTRIBUTION_BYTES, MAX_CONTRIBUTION_TRIS,
    MAX_TOTAL_SOCIAL_BYTES, MAX_TOTAL_SOCIAL_TRIS, WORLD_CONTRIBUTION_SCHEMA,
};
