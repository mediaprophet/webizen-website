//! Mounted cartridge deck with overlay precedence, budgets, and rollback on eject.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use serde::{Deserialize, Serialize};

use crate::asset_table::CartridgeAssetRegistry;
use crate::manifest::{CartridgeKind, CartridgeManifest};
use crate::verify::{detect_container_kind, sha256_hex, validate_manifest};

pub const DEFAULT_MAX_SLOTS: usize = 32;
pub const DEFAULT_MAX_TOTAL_BYTES: usize = 512 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CartridgeSlot {
    pub manifest: CartridgeManifest,
    pub source_origin: String,
    pub is_user_overlay: bool,
    pub raw_container_bytes: usize,
    pub mounted_at_seq: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartridgeMountReceipt {
    pub id: String,
    pub title: String,
    pub kind: CartridgeKind,
    pub source_origin: String,
    pub is_user_overlay: bool,
    pub mounted_at_seq: u64,
    pub asset_count: usize,
    pub texture_digest_count: usize,
    pub species_count: usize,
    pub temporal_event_count: usize,
    pub archival_plate_count: usize,
    pub q42_volume_count: usize,
    pub vibe_script_count: usize,
    pub hmc_bundle_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawContainerMountInfo {
    pub name: String,
    pub kind: String,
    pub bytes: usize,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartridgeEjectReceipt {
    pub id: String,
    pub ejected: bool,
    pub remaining_slots: usize,
    pub registry_rebuilt: bool,
}

/// Manages mounted cartridge slots, enforces slot/byte budgets, and keeps the
/// lookup registry strictly synchronized with `UserOverlay > explicit > boot` precedence.
#[derive(Clone, Debug)]
pub struct CartridgeDeck {
    slots: Vec<CartridgeSlot>,
    registry: CartridgeAssetRegistry,
    max_slots: usize,
    max_total_bytes: usize,
    next_seq: u64,
    total_raw_bytes: usize,
}

impl Default for CartridgeDeck {
    fn default() -> Self {
        Self::new()
    }
}

impl CartridgeDeck {
    pub fn new() -> Self {
        Self::with_budgets(DEFAULT_MAX_SLOTS, DEFAULT_MAX_TOTAL_BYTES)
    }

    pub fn with_budgets(max_slots: usize, max_total_bytes: usize) -> Self {
        Self {
            slots: Vec::new(),
            registry: CartridgeAssetRegistry::new(),
            max_slots,
            max_total_bytes,
            next_seq: 1,
            total_raw_bytes: 0,
        }
    }

    fn slot_precedence(slot: &CartridgeSlot) -> (u8, u64) {
        let tier = if slot.is_user_overlay || slot.manifest.kind == CartridgeKind::UserOverlay {
            2
        } else if slot.source_origin.starts_with("boot:") {
            0
        } else {
            1
        };
        (tier, slot.mounted_at_seq)
    }

    fn rebuild_registry(&mut self) {
        let mut order: Vec<usize> = (0..self.slots.len()).collect();
        order.sort_by_key(|&idx| Self::slot_precedence(&self.slots[idx]));
        let mut rebuilt = CartridgeAssetRegistry::new();
        for idx in order {
            rebuilt.apply_manifest(&self.slots[idx].manifest);
        }
        self.registry = rebuilt;
    }

    pub fn mount_manifest(
        &mut self,
        manifest: CartridgeManifest,
        source_origin: impl Into<String>,
        is_user_overlay: bool,
    ) -> Result<CartridgeMountReceipt, String> {
        validate_manifest(&manifest)?;
        let source_origin = source_origin.into();
        let existing_idx = self.slots.iter().position(|s| s.manifest.id == manifest.id);
        if existing_idx.is_none() && self.slots.len() >= self.max_slots {
            return Err(format!(
                "Cartridge deck full ({}/{} slots)",
                self.slots.len(),
                self.max_slots
            ));
        }

        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let overlay = is_user_overlay || manifest.kind == CartridgeKind::UserOverlay;

        let receipt = CartridgeMountReceipt {
            id: manifest.id.clone(),
            title: manifest.title.clone(),
            kind: manifest.kind,
            source_origin: source_origin.clone(),
            is_user_overlay: overlay,
            mounted_at_seq: seq,
            asset_count: manifest.assets.len(),
            texture_digest_count: manifest.texture_digests.len(),
            species_count: manifest.species.len(),
            temporal_event_count: manifest.temporal_events.len(),
            archival_plate_count: manifest.archival_plates.len(),
            q42_volume_count: manifest.q42_volumes.len(),
            vibe_script_count: manifest.vibe_scripts.len(),
            hmc_bundle_count: manifest.hmc_bundles.len(),
        };

        let slot = CartridgeSlot {
            manifest,
            source_origin,
            is_user_overlay: overlay,
            raw_container_bytes: 0,
            mounted_at_seq: seq,
        };

        if let Some(idx) = existing_idx {
            self.total_raw_bytes = self
                .total_raw_bytes
                .saturating_sub(self.slots[idx].raw_container_bytes);
            self.slots[idx] = slot;
        } else {
            self.slots.push(slot);
        }
        self.rebuild_registry();
        Ok(receipt)
    }

    pub fn mount_manifest_yaml_ld(
        &mut self,
        yaml_str: &str,
        source_origin: impl Into<String>,
        is_user_overlay: bool,
    ) -> Result<CartridgeMountReceipt, String> {
        let manifest = crate::codec::parse_manifest_yaml_ld(yaml_str)?;
        self.mount_manifest(manifest, source_origin, is_user_overlay)
    }

    pub fn mount_manifest_cborld(
        &mut self,
        bytes: &[u8],
        source_origin: impl Into<String>,
        is_user_overlay: bool,
    ) -> Result<CartridgeMountReceipt, String> {
        let manifest = crate::codec::parse_manifest_cborld(bytes)?;
        self.mount_manifest(manifest, source_origin, is_user_overlay)
    }

    pub fn mount_manifest_bytes(
        &mut self,
        bytes: &[u8],
        source_origin: impl Into<String>,
        is_user_overlay: bool,
    ) -> Result<CartridgeMountReceipt, String> {
        let manifest = crate::codec::parse_manifest_bytes(bytes)?;
        self.mount_manifest(manifest, source_origin, is_user_overlay)
    }

    pub fn mount_manifest_json(
        &mut self,
        json_str: &str,
        source_origin: impl Into<String>,
        is_user_overlay: bool,
    ) -> Result<CartridgeMountReceipt, String> {
        let manifest: CartridgeManifest = serde_json::from_str(json_str)
            .map_err(|e| format!("Failed to parse cartridge manifest JSON: {e}"))?;
        self.mount_manifest(manifest, source_origin, is_user_overlay)
    }

    pub fn mount_raw_container(
        &mut self,
        name: impl Into<String>,
        bytes: &[u8],
    ) -> Result<RawContainerMountInfo, String> {
        let kind = detect_container_kind(bytes)?;
        let sha256 = sha256_hex(bytes);
        if !kind.is_cartridge_manifest()
            && !self.slots.iter().any(|s| s.source_origin == format!("raw:{sha256}"))
        {
            let projected = self
                .total_raw_bytes
                .checked_add(bytes.len())
                .ok_or_else(|| "Cartridge byte budget overflow".to_string())?;
            if projected > self.max_total_bytes {
                return Err(format!(
                    "Cartridge byte budget exceeded ({projected}/{} bytes)",
                    self.max_total_bytes
                ));
            }
            self.total_raw_bytes = projected;
        }
        Ok(RawContainerMountInfo {
            name: name.into(),
            kind: kind.as_str().to_string(),
            bytes: bytes.len(),
            sha256,
        })
    }

    pub fn eject_cartridge(&mut self, id: &str) -> Result<CartridgeEjectReceipt, String> {
        let pos = self
            .slots
            .iter()
            .position(|s| s.manifest.id == id)
            .ok_or_else(|| format!("Cartridge '{id}' is not mounted"))?;
        let removed = self.slots.remove(pos);
        self.total_raw_bytes = self
            .total_raw_bytes
            .saturating_sub(removed.raw_container_bytes);
        self.rebuild_registry();
        Ok(CartridgeEjectReceipt {
            id: removed.manifest.id,
            ejected: true,
            remaining_slots: self.slots.len(),
            registry_rebuilt: true,
        })
    }

    pub fn registry(&self) -> &CartridgeAssetRegistry {
        &self.registry
    }

    pub fn list_slots(&self) -> &[CartridgeSlot] {
        &self.slots
    }

    pub fn total_raw_bytes(&self) -> usize {
        self.total_raw_bytes
    }

    pub fn mounted_receipts_json(&self) -> String {
        let receipts: Vec<CartridgeMountReceipt> = self
            .slots
            .iter()
            .map(|s| CartridgeMountReceipt {
                id: s.manifest.id.clone(),
                title: s.manifest.title.clone(),
                kind: s.manifest.kind,
                source_origin: s.source_origin.clone(),
                is_user_overlay: s.is_user_overlay,
                mounted_at_seq: s.mounted_at_seq,
                asset_count: s.manifest.assets.len(),
                texture_digest_count: s.manifest.texture_digests.len(),
                species_count: s.manifest.species.len(),
                temporal_event_count: s.manifest.temporal_events.len(),
                archival_plate_count: s.manifest.archival_plates.len(),
                q42_volume_count: s.manifest.q42_volumes.len(),
                vibe_script_count: s.manifest.vibe_scripts.len(),
                hmc_bundle_count: s.manifest.hmc_bundles.len(),
            })
            .collect();
        serde_json::to_string(&receipts).unwrap_or_else(|_| "[]".into())
    }
}
