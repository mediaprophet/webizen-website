// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust cartridge manifest, verification, asset registry, and deck runtime.
//! Compiles on both native targets and `wasm32-unknown-unknown` with zero `web-sys` dependency.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

#![forbid(unsafe_code)]
pub mod asset_table;
pub mod codec;
pub mod deck;
pub mod manifest;
pub mod realism_rig;
pub mod verify;

#[cfg(test)]
mod tests;

pub use asset_table::{decode_sha256_bytes, CartridgeAssetRegistry};
pub use codec::{
    encode_manifest_cborld, encode_manifest_yaml_ld, encode_yaml_value, parse_index_bytes,
    parse_manifest_bytes, parse_manifest_cborld, parse_manifest_yaml_ld, parse_yaml_value,
};
pub use deck::{
    CartridgeDeck, CartridgeEjectReceipt, CartridgeMountReceipt, CartridgeSlot,
    RawContainerMountInfo, DEFAULT_MAX_SLOTS, DEFAULT_MAX_TOTAL_BYTES,
};
pub use manifest::{
    CartridgeArchivalPlate, CartridgeAssetSpec, CartridgeIndex, CartridgeIndexEntry,
    CartridgeKind, CartridgeManifest, CartridgeResourceRef, CartridgeSpeciesSpec,
    CartridgeTemporalPin, TextureDigestEntry, CANONICAL_CIVICS_NS_PREFIX,
    CANONICAL_MULTI_SCALE_LAYERS, CARTRIDGE_INDEX_SCHEMA, CARTRIDGE_SCHEMA,
    YAML_LD_Q42_MEDIA_TYPE, YAML_LD_Q42_SCHEMA, YAML_LD_Q42_V21_SCHEMA,
};
pub use realism_rig::{
    is_known_bioluminescent_fungus, CartridgeBiosphereGuild, CartridgeRealismRig,
};
pub use verify::{
    contains_forbidden_vocabulary, detect_container_kind, is_safe_url, is_valid_sha256_hex,
    sha256_hex, validate_index, validate_manifest, validate_yaml_ld_q42_envelope, verify_sha256,
    ContainerKind, MAGIC_10D, MAGIC_CBORLD, MAGIC_EMF, MAGIC_HMC, MAGIC_M64, MAGIC_Q42, MAGIC_QAC,
};
