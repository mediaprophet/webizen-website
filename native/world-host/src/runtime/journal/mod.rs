// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Local Private OPFS Field Journal, `.q42j` `MutableQ42Session`, & cold-path HMC pack validation.
//!
//! Pure-Rust local-first journal enforcing `storage_scope == "local-private-opfs"` with
//! zero cloud telemetry, strict multi-role ledger isolation, deterministic JSON/YAML-LD
//! serialization, `.q42j` transaction framing, and cold-path `.hmc`/`.10d` validation.

mod model;
#[cfg(feature = "qualia-runtime")]
pub mod pack_validation;
#[cfg(feature = "qualia-runtime")]
pub mod q42j_session;

#[cfg(target_arch = "wasm32")]
pub mod wasm_storage;

#[cfg(test)]
mod tests;

pub use model::LocalFieldJournal;
#[cfg(not(target_arch = "wasm32"))]
pub use model::{
    JournalUpdatePayload, JOURNAL_LOCAL_STORAGE_KEY, JOURNAL_OPFS_FILENAME,
    LOCAL_FIELD_JOURNAL_SCHEMA,
};
#[cfg(feature = "qualia-runtime")]
pub use pack_validation::{skeletal_counts, verify_10d_asset, verify_hmc_pack};
#[cfg(feature = "qualia-runtime")]
pub use q42j_session::Q42jSessionJournal;
