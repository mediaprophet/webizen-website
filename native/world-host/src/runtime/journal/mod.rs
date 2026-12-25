//! Local Private OPFS Field Journal & Multi-Role Persistence (`webizen.local-field-journal/v1`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Pure-Rust local-first journal enforcing `storage_scope == "local-private-opfs"` with
//! zero cloud telemetry, strict multi-role ledger isolation, deterministic JSON serialization,
//! and optional `#[cfg(target_arch = "wasm32")]` browser localStorage / OPFS helpers.

#![allow(dead_code)]

mod model;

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
