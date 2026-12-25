//! Rebuildable asset, texture-digest, species, temporal, and archival registry.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use std::collections::BTreeMap;

use crate::manifest::{
    CartridgeArchivalPlate, CartridgeAssetSpec, CartridgeManifest, CartridgeSpeciesSpec,
    CartridgeTemporalPin, TextureDigestEntry,
};

/// Decode a 64-character hexadecimal SHA-256 string into raw 32-byte digest form.
pub fn decode_sha256_bytes(hex: &str) -> Option<[u8; 32]> {
    let trimmed = hex.trim();
    if trimmed.len() != 64 {
        return None;
    }
    let raw = trimmed.as_bytes();
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        let hi = hex_nibble(raw[i * 2])?;
        let lo = hex_nibble(raw[i * 2 + 1])?;
        *slot = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Unified lookup registry populated from mounted cartridges in precedence order.
#[derive(Clone, Debug, Default)]
pub struct CartridgeAssetRegistry {
    assets_by_id: BTreeMap<String, CartridgeAssetSpec>,
    asset_ids_by_role: BTreeMap<String, Vec<String>>,
    asset_id_by_organ: BTreeMap<String, String>,
    asset_id_by_frame: BTreeMap<String, String>,
    textures_by_hex: BTreeMap<String, TextureDigestEntry>,
    textures_by_bytes: BTreeMap<[u8; 32], String>,
    species_by_slug: BTreeMap<String, CartridgeSpeciesSpec>,
    temporal_events: Vec<CartridgeTemporalPin>,
    archival_plates: Vec<CartridgeArchivalPlate>,
    origin_wgs84: Option<[f64; 3]>,
    realism_rig: Option<crate::realism_rig::CartridgeRealismRig>,
}

impl CartridgeAssetRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Overlay `manifest` onto this registry. Later calls override earlier entries
    /// for matching IDs, organ slugs, frame IDs, texture digests, and species slugs.
    pub fn apply_manifest(&mut self, manifest: &CartridgeManifest) {
        if let Some(origin) = manifest.origin_wgs84 {
            self.origin_wgs84 = Some(origin);
        }
        if let Some(rig) = &manifest.realism_rig {
            self.realism_rig = Some(rig.clone());
        }

        for asset in &manifest.assets {
            let mut normalized = asset.clone();
            if !normalized.sha256.is_empty() {
                normalized.sha256 = normalized.sha256.trim().to_ascii_lowercase();
            }
            let id = normalized.id.clone();

            if let Some(prev) = self.assets_by_id.insert(id.clone(), normalized.clone()) {
                self.remove_secondary_indexes(&prev);
            }

            if !normalized.role.is_empty() {
                let role_key = normalized.role.to_ascii_lowercase();
                let list = self.asset_ids_by_role.entry(role_key).or_default();
                if !list.iter().any(|existing| existing == &id) {
                    list.push(id.clone());
                }
            }
            if let Some(organ) = normalized.organ_slug.as_deref() {
                let key = organ.trim().to_ascii_lowercase();
                if !key.is_empty() {
                    self.asset_id_by_organ.insert(key, id.clone());
                }
            }
            if let Some(frame) = normalized.frame_id.as_deref() {
                let key = frame.trim().to_string();
                if !key.is_empty() {
                    self.asset_id_by_frame.entry(key).or_insert(id);
                }
            }
        }

        for tex in &manifest.texture_digests {
            let hex = tex.sha256.trim().to_ascii_lowercase();
            let mut normalized = tex.clone();
            normalized.sha256 = hex.clone();
            if let Some(raw) = decode_sha256_bytes(&hex) {
                self.textures_by_bytes.insert(raw, hex.clone());
            }
            self.textures_by_hex.insert(hex, normalized);
        }

        for spec in &manifest.species {
            let slug = spec.slug.trim().to_ascii_lowercase();
            let mut normalized = spec.clone();
            if !normalized.sha256.is_empty() {
                normalized.sha256 = normalized.sha256.trim().to_ascii_lowercase();
            }
            self.species_by_slug.insert(slug, normalized);
        }

        for event in &manifest.temporal_events {
            if let Some(existing) = self.temporal_events.iter_mut().find(|e| {
                e.date_label == event.date_label && e.title == event.title
            }) {
                *existing = event.clone();
            } else {
                self.temporal_events.push(event.clone());
            }
        }

        for plate in &manifest.archival_plates {
            if let Some(existing) = self.archival_plates.iter_mut().find(|p| {
                p.title == plate.title && p.year == plate.year
            }) {
                *existing = plate.clone();
            } else {
                self.archival_plates.push(plate.clone());
            }
        }
    }

    fn remove_secondary_indexes(&mut self, prev: &CartridgeAssetSpec) {
        if !prev.role.is_empty() {
            let role_key = prev.role.to_ascii_lowercase();
            if let Some(list) = self.asset_ids_by_role.get_mut(&role_key) {
                list.retain(|existing| existing != &prev.id);
                if list.is_empty() {
                    self.asset_ids_by_role.remove(&role_key);
                }
            }
        }
        if let Some(organ) = prev.organ_slug.as_deref() {
            let key = organ.trim().to_ascii_lowercase();
            if self.asset_id_by_organ.get(&key).map(String::as_str) == Some(prev.id.as_str()) {
                self.asset_id_by_organ.remove(&key);
            }
        }
        if let Some(frame) = prev.frame_id.as_deref() {
            let key = frame.trim();
            if self.asset_id_by_frame.get(key).map(String::as_str) == Some(prev.id.as_str()) {
                self.asset_id_by_frame.remove(key);
            }
        }
    }

    pub fn asset(&self, id: &str) -> Option<&CartridgeAssetSpec> {
        self.assets_by_id.get(id)
    }

    pub fn expected_sha256(&self, id: &str) -> Option<&str> {
        self.assets_by_id
            .get(id)
            .map(|a| a.sha256.as_str())
            .filter(|s| !s.is_empty())
    }

    pub fn assets_by_role(&self, role: &str) -> Vec<&CartridgeAssetSpec> {
        let key = role.trim().to_ascii_lowercase();
        self.asset_ids_by_role
            .get(&key)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| self.assets_by_id.get(id))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn asset_by_organ(&self, organ_slug: &str) -> Option<&CartridgeAssetSpec> {
        let key = organ_slug.trim().to_ascii_lowercase();
        let id = self.asset_id_by_organ.get(&key)?;
        self.assets_by_id.get(id)
    }

    pub fn asset_by_frame(&self, frame_id: &str) -> Option<&CartridgeAssetSpec> {
        let id = self.asset_id_by_frame.get(frame_id.trim())?;
        self.assets_by_id.get(id)
    }

    pub fn texture_candidates_hex(&self, hex: &str) -> Option<&[String]> {
        let key = hex.trim().to_ascii_lowercase();
        self.textures_by_hex
            .get(&key)
            .map(|e| e.candidates.as_slice())
    }

    pub fn texture_candidates_bytes(&self, digest: &[u8; 32]) -> Option<&[String]> {
        let hex = self.textures_by_bytes.get(digest)?;
        self.textures_by_hex
            .get(hex)
            .map(|e| e.candidates.as_slice())
    }

    pub fn texture_entry_hex(&self, hex: &str) -> Option<&TextureDigestEntry> {
        let key = hex.trim().to_ascii_lowercase();
        self.textures_by_hex.get(&key)
    }

    pub fn species(&self, slug: &str) -> Option<&CartridgeSpeciesSpec> {
        let key = slug.trim().to_ascii_lowercase();
        self.species_by_slug.get(&key)
    }

    pub fn all_species(&self) -> Vec<&CartridgeSpeciesSpec> {
        self.species_by_slug.values().collect()
    }

    pub fn temporal_events(&self) -> &[CartridgeTemporalPin] {
        &self.temporal_events
    }

    pub fn archival_plates(&self) -> &[CartridgeArchivalPlate] {
        &self.archival_plates
    }

    pub fn origin_wgs84(&self) -> Option<[f64; 3]> {
        self.origin_wgs84
    }

    pub fn realism_rig(&self) -> Option<&crate::realism_rig::CartridgeRealismRig> {
        self.realism_rig.as_ref()
    }
}
