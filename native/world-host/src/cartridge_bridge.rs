//! Process-local Cartridge Deck bridge shared by both `wasm32` (`runtime`) and native
//! tests (`pack_host`), backed by `webizen_cartridge::CartridgeDeck`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use webizen_cartridge::{
    CartridgeArchivalPlate, CartridgeAssetSpec, CartridgeDeck, CartridgeIndex,
    CartridgeMountReceipt, CartridgeRealismRig, CartridgeSpeciesSpec, CartridgeTemporalPin,
    RawContainerMountInfo,
};

thread_local! {
    static CARTRIDGE_DECK: RefCell<CartridgeDeck> = RefCell::new(CartridgeDeck::new());
}

/// Mount a `yaml-ld-q42/v2`, W3C CBOR-LD (`0xD9 0x05 0x01`), or legacy JSON cartridge manifest.
pub(crate) fn mount_cartridge_manifest_bytes(
    bytes: &[u8],
    source_origin: &str,
    is_user_overlay: bool,
) -> Result<CartridgeMountReceipt, String> {
    CARTRIDGE_DECK.with(|deck| {
        deck.borrow_mut()
            .mount_manifest_bytes(bytes, source_origin, is_user_overlay)
    })
}

/// Parse and validate a cartridge index from `yaml-ld-q42/v2`, CBOR-LD, or legacy JSON bytes.
pub(crate) fn parse_cartridge_index_bytes(bytes: &[u8]) -> Result<CartridgeIndex, String> {
    webizen_cartridge::parse_index_bytes(bytes)
}

/// Mount a legacy `webizen.cartridge/v1` JSON manifest into the active deck.
pub(crate) fn mount_cartridge_manifest_json(
    json_str: &str,
    source_origin: &str,
    is_user_overlay: bool,
) -> Result<CartridgeMountReceipt, String> {
    CARTRIDGE_DECK.with(|deck| {
        deck.borrow_mut()
            .mount_manifest_json(json_str, source_origin, is_user_overlay)
    })
}

/// Sniff, validate, and record a raw cartridge container (`.hmc`, `.q42`, `.10d`, `.emf`,
/// `.m64`, `.qac`, `.vibe`, `.n3`, `.cborld`, or `.cartridge.q42.yaml`).
pub(crate) fn mount_cartridge_raw_bytes(
    name: &str,
    bytes: &[u8],
) -> Result<RawContainerMountInfo, String> {
    CARTRIDGE_DECK.with(|deck| deck.borrow_mut().mount_raw_container(name, bytes))
}

/// Eject a mounted cartridge by ID, rebuilding the active asset registry cleanly.
pub(crate) fn eject_cartridge_by_id(id: &str) -> Result<String, String> {
    CARTRIDGE_DECK.with(|deck| {
        let receipt = deck.borrow_mut().eject_cartridge(id)?;
        serde_json::to_string(&receipt).map_err(|e| format!("eject receipt JSON error: {e}"))
    })
}

/// Return JSON listing all currently mounted cartridge slots and receipts.
pub(crate) fn list_mounted_cartridges_json() -> String {
    CARTRIDGE_DECK.with(|deck| deck.borrow().mounted_receipts_json())
}

/// Look up an asset specification by ID across mounted cartridges.
pub(crate) fn cartridge_asset(id: &str) -> Option<CartridgeAssetSpec> {
    CARTRIDGE_DECK.with(|deck| deck.borrow().registry().asset(id).cloned())
}

/// Look up the verified expected SHA-256 hex digest for an asset ID (`""` when unmounted).
pub(crate) fn cartridge_expected_sha256(id: &str) -> String {
    CARTRIDGE_DECK.with(|deck| {
        deck.borrow()
            .registry()
            .expected_sha256(id)
            .unwrap_or_default()
            .to_string()
    })
}

/// Look up the verified SHA-256 hex digest for a cartridge `q42_volumes` / `vibe_scripts` /
/// `hmc_bundles` resource ID (used by `statistics_hud` for ABS cubes, etc.).
pub(crate) fn cartridge_resource_sha256(id: &str) -> Option<String> {
    CARTRIDGE_DECK.with(|deck| {
        let d = deck.borrow();
        let wanted = id.trim();
        for slot in d.list_slots().iter().rev() {
            for r in slot
                .manifest
                .q42_volumes
                .iter()
                .chain(slot.manifest.vibe_scripts.iter())
                .chain(slot.manifest.hmc_bundles.iter())
            {
                if r.id == wanted && !r.sha256.is_empty() {
                    return Some(r.sha256.clone());
                }
            }
        }
        None
    })
}

/// Look up candidate texture URLs matching a raw 32-byte SHA-256 digest.
pub(crate) fn cartridge_texture_candidates(digest: &[u8; 32]) -> Vec<String> {
    CARTRIDGE_DECK.with(|deck| {
        deck.borrow()
            .registry()
            .texture_candidates_bytes(digest)
            .map(|c| c.to_vec())
            .unwrap_or_default()
    })
}

/// Return all species specifications hydrated from mounted cartridges.
pub(crate) fn cartridge_all_species() -> Vec<CartridgeSpeciesSpec> {
    CARTRIDGE_DECK.with(|deck| {
        deck.borrow()
            .registry()
            .all_species()
            .into_iter()
            .cloned()
            .collect()
    })
}

/// Return all temporal event pins hydrated from mounted cartridges.
pub(crate) fn cartridge_temporal_events() -> Vec<CartridgeTemporalPin> {
    CARTRIDGE_DECK.with(|deck| deck.borrow().registry().temporal_events().to_vec())
}

/// Return all archival plates hydrated from mounted cartridges.
pub(crate) fn cartridge_archival_plates() -> Vec<CartridgeArchivalPlate> {
    CARTRIDGE_DECK.with(|deck| deck.borrow().registry().archival_plates().to_vec())
}

/// Return the WGS84 origin override supplied by mounted cartridges, if any.
pub(crate) fn cartridge_origin_wgs84() -> Option<[f64; 3]> {
    CARTRIDGE_DECK.with(|deck| deck.borrow().registry().origin_wgs84())
}

/// Return the active `synth.realism-rig/v1` rig from mounted cartridges, if any.
pub(crate) fn cartridge_realism_rig() -> Option<CartridgeRealismRig> {
    CARTRIDGE_DECK.with(|deck| deck.borrow().registry().realism_rig().cloned())
}

/// Snapshot all asset ID -> SHA-256 pins (used to push pins into `runtime::play`).
pub(crate) fn cartridge_pin_map_snapshot() -> BTreeMap<String, String> {
    CARTRIDGE_DECK.with(|deck| {
        let d = deck.borrow();
        let mut map = BTreeMap::new();
        for slot in d.list_slots() {
            for asset in &slot.manifest.assets {
                if !asset.sha256.is_empty() {
                    map.insert(asset.id.clone(), asset.sha256.trim().to_ascii_lowercase());
                }
            }
        }
        map
    })
}

/// Snapshot character LOD SHA-256 overrides keyed by URL/id.
pub(crate) fn cartridge_character_sha256(id: &str) -> String {
    cartridge_expected_sha256(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deck_bridge_mounts_queries_and_ejects_cleanly() {
        let json = r#"{
            "schema": "webizen.cartridge/v1",
            "id": "bridge-smoke",
            "title": "Bridge Smoke",
            "version": "1.0.0",
            "kind": "user-overlay",
            "origin_wgs84": [-35.29, 149.07, 541.0],
            "assets": [{
                "id": "bridge-smoke-asset",
                "url": "/data/smoke.10d",
                "sha256": "1111111111111111111111111111111111111111111111111111111111111111"
            }],
            "q42_volumes": [{
                "id": "bridge-smoke-q42",
                "url": "/data/smoke.q42",
                "sha256": "2222222222222222222222222222222222222222222222222222222222222222"
            }]
        }"#;
        mount_cartridge_manifest_json(json, "test:smoke", true).expect("mount");
        assert_eq!(
            cartridge_expected_sha256("bridge-smoke-asset"),
            "1111111111111111111111111111111111111111111111111111111111111111"
        );
        assert_eq!(
            cartridge_resource_sha256("bridge-smoke-q42").as_deref(),
            Some("2222222222222222222222222222222222222222222222222222222222222222")
        );
        assert!(cartridge_origin_wgs84().is_some());
        eject_cartridge_by_id("bridge-smoke").expect("eject");
        assert_eq!(cartridge_expected_sha256("bridge-smoke-asset"), "");
    }
}
