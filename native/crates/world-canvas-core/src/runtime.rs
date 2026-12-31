// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Platform-free `ConstructRuntimeCore` uniting signed cartridges, `.q42` volumes,
//! TOC-ranged `.hmc`/`.10d` (`HOLO 0x0306`), `.vibe`/`VBC1`, 64 Hz `etalon-sim`,
//! `CivicsSim` hook, and local `.q42j` evidentiary journal hook.

use crate::error::CoreError;
use crate::hmc_toc::{decode_hmc_toc, HmcTocHandle, MAX_RANGED_ENTRY_BYTES};
use crate::holo::{validate_10d_holo_container, MountedHolo10d};
use crate::hooks::{
    CivicsSimHook, ConstructStepReport, JournalHook, LocalQ42jJournal, NoopCivicsSimHook,
    Q42jRecord, SimTickSummary, LOCAL_Q42J_STORAGE_SCOPE, Q42J_RECORD_SCHEMA,
};
use crate::vibe_runtime::VibeControllerBank;
use anvil_core::AnvilHwProfile;
use etalon_sim::time::{FixedTimestepAccumulator, FIXED_DELTA_SECONDS};
use qualia_core_db::vibe_host::PoetSnapshot;
use serde_json::json;
use std::collections::BTreeMap;
use vibe::Value as VibeValue;
use webizen_cartridge::{
    parse_manifest_bytes, sha256_hex, validate_manifest, CartridgeDeck, CartridgeManifest,
    CartridgeMountReceipt,
};

/// Platform-free Construct world runtime core (zero `web_sys`, `js_sys`, or `wasm_bindgen`).
pub struct ConstructRuntimeCore<C: CivicsSimHook = NoopCivicsSimHook, J: JournalHook = LocalQ42jJournal>
{
    deck: CartridgeDeck,
    poet: PoetSnapshot,
    hmc_tocs: BTreeMap<String, HmcTocHandle>,
    holo_assets: BTreeMap<String, MountedHolo10d>,
    vibe_bank: VibeControllerBank,
    q42_digests: BTreeMap<String, String>,
    sim_clock: FixedTimestepAccumulator,
    hw_profile: AnvilHwProfile,
    civics: C,
    journal: J,
    next_journal_seq: u64,
}

impl ConstructRuntimeCore<NoopCivicsSimHook, LocalQ42jJournal> {
    /// Construct a standalone core with default no-op civics hook and local `.q42j` journal.
    pub fn new(hw_profile: AnvilHwProfile) -> Self {
        Self::with_hooks(hw_profile, NoopCivicsSimHook::default(), LocalQ42jJournal::new())
    }
}

impl<C: CivicsSimHook, J: JournalHook> ConstructRuntimeCore<C, J> {
    /// Construct a core wired to host-supplied `CivicsSimHook` and `JournalHook` implementations.
    pub fn with_hooks(hw_profile: AnvilHwProfile, civics: C, journal: J) -> Self {
        Self {
            deck: CartridgeDeck::default(),
            poet: PoetSnapshot::default(),
            hmc_tocs: BTreeMap::new(),
            holo_assets: BTreeMap::new(),
            vibe_bank: VibeControllerBank::new(),
            q42_digests: BTreeMap::new(),
            sim_clock: FixedTimestepAccumulator::new(),
            hw_profile,
            civics,
            journal,
            next_journal_seq: 1,
        }
    }

    fn verify_optional_sha256(
        label: &str,
        bytes: &[u8],
        expected_sha256_hex: Option<&str>,
    ) -> Result<String, CoreError> {
        let actual = sha256_hex(bytes);
        if let Some(expected) = expected_sha256_hex {
            let norm = expected.trim().to_ascii_lowercase();
            if norm.len() != 64 || !norm.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(CoreError::InvalidDigest {
                    label: label.to_string(),
                    detail: format!("expected 64 hex chars, got '{}'", expected.trim()),
                });
            }
            if actual != norm {
                return Err(CoreError::DigestMismatch {
                    label: label.to_string(),
                    expected: norm,
                    actual,
                });
            }
        }
        Ok(actual)
    }

    fn record_journal(
        &mut self,
        kind: &str,
        subject: &str,
        payload_sha256: &str,
        detail: serde_json::Value,
    ) -> Result<(), CoreError> {
        let seq = self.next_journal_seq;
        self.journal.append(Q42jRecord {
            schema: Q42J_RECORD_SCHEMA.to_string(),
            storage_scope: LOCAL_Q42J_STORAGE_SCOPE.to_string(),
            seq,
            sim_step: self.sim_clock.total_steps,
            kind: kind.to_string(),
            subject: subject.to_string(),
            payload_sha256: payload_sha256.to_string(),
            detail,
        })?;
        self.next_journal_seq = seq + 1;
        Ok(())
    }

    /// Parse, validate (`yaml-ld-q42/v2`), verify optional SHA-256, and mount a cartridge manifest.
    pub fn mount_cartridge_bytes(
        &mut self,
        manifest_bytes: &[u8],
        source_origin: impl Into<String>,
        is_user_overlay: bool,
        expected_sha256_hex: Option<&str>,
    ) -> Result<CartridgeMountReceipt, CoreError> {
        let digest = Self::verify_optional_sha256("cartridge-manifest", manifest_bytes, expected_sha256_hex)?;
        let manifest: CartridgeManifest =
            parse_manifest_bytes(manifest_bytes).map_err(CoreError::Cartridge)?;
        validate_manifest(&manifest).map_err(CoreError::Cartridge)?;
        let id = manifest.id.clone();
        let receipt = self
            .deck
            .mount_manifest(manifest, source_origin, is_user_overlay)
            .map_err(CoreError::Cartridge)?;
        self.record_journal(
            "cartridge.mounted",
            &id,
            &digest,
            json!({
                "mounted_at_seq": receipt.mounted_at_seq,
                "title": receipt.title,
                "source_origin": receipt.source_origin,
                "is_user_overlay": receipt.is_user_overlay,
            }),
        )?;
        Ok(receipt)
    }

    /// Verify optional SHA-256 and admit a `.q42` volume into `PoetSnapshot`.
    pub fn mount_q42_volume(
        &mut self,
        pack_identity: &str,
        entry_key: &str,
        q42_bytes: &[u8],
        expected_sha256_hex: Option<&str>,
    ) -> Result<usize, CoreError> {
        let digest = Self::verify_optional_sha256(entry_key, q42_bytes, expected_sha256_hex)?;
        if q42_bytes.len() < 8 || q42_bytes[..3] != *b"Q42" {
            return Err(CoreError::Q42Admission(format!("{pack_identity} is not a Q42VOL volume")));
        }
        let receipt = self
            .poet
            .admit_q42_slice(q42_bytes, pack_identity, entry_key, None, true)
            .map_err(CoreError::Q42Admission)?;
        self.q42_digests.insert(entry_key.to_string(), digest.clone());
        self.record_journal(
            "q42.admitted",
            entry_key,
            &digest,
            json!({ "pack_identity": pack_identity, "quin_count": receipt.quin_count }),
        )?;
        Ok(receipt.quin_count)
    }

    /// Probe a `QBDL` `.hmc` header + CBOR TOC footer and register its handle for ranged loads.
    pub fn probe_hmc_toc(
        &mut self,
        hmc_id: impl Into<String>,
        header_bytes: &[u8],
        index_bytes: &[u8],
    ) -> Result<&HmcTocHandle, CoreError> {
        let id = hmc_id.into();
        let toc = decode_hmc_toc(id.clone(), header_bytes, index_bytes)?;
        let digest = sha256_hex(index_bytes);
        let entry_count = toc.entries.len();
        self.hmc_tocs.insert(id.clone(), toc);
        self.record_journal(
            "hmc.toc_probed",
            &id,
            &digest,
            json!({ "entry_count": entry_count }),
        )?;
        Ok(self.hmc_tocs.get(&id).expect("inserted toc"))
    }

    /// Verify a ranged `.hmc` entry payload against its TOC SHA-256 and return `Ok(())`.
    pub fn verify_ranged_hmc_entry(
        &self,
        hmc_id: &str,
        entry_key: &str,
        payload: &[u8],
    ) -> Result<(), CoreError> {
        let toc = self.hmc_tocs.get(hmc_id).ok_or_else(|| CoreError::HmcEntryMissing {
            hmc_id: hmc_id.to_string(),
            entry_key: entry_key.to_string(),
        })?;
        toc.verify_entry_payload(entry_key, payload, MAX_RANGED_ENTRY_BYTES)?;
        Ok(())
    }

    /// Verify optional SHA-256 and validate a `.10d` v2 container carries a sole canonical `HOLO 0x0306` field.
    pub fn mount_10d_holo(
        &mut self,
        asset_id: impl Into<String>,
        container_bytes: &[u8],
        expected_sha256_hex: Option<&str>,
    ) -> Result<&MountedHolo10d, CoreError> {
        let id = asset_id.into();
        let digest = Self::verify_optional_sha256(&id, container_bytes, expected_sha256_hex)?;
        let mounted = validate_10d_holo_container(id.clone(), container_bytes)?;
        self.holo_assets.insert(id.clone(), mounted);
        self.record_journal(
            "holo10d.mounted",
            &id,
            &digest,
            json!({ "field_kind": "0x0306", "bytes": container_bytes.len() }),
        )?;
        Ok(self.holo_assets.get(&id).expect("inserted holo asset"))
    }

    /// Compile and cache a VibeScript `.vibe` controller as `"VBC1"` bytecode.
    pub fn mount_vibe_source(
        &mut self,
        cache_key: impl Into<String>,
        source: &str,
        expected_sha256_hex: Option<&str>,
    ) -> Result<(), CoreError> {
        let key = cache_key.into();
        let digest = Self::verify_optional_sha256(&key, source.as_bytes(), expected_sha256_hex)?;
        self.vibe_bank.mount_source(key.clone(), source)?;
        self.record_journal("vibe.mounted", &key, &digest, json!({ "format": "source" }))
    }

    /// Decode and cache a pre-compiled `"VBC1"` controller chunk.
    pub fn mount_vbc1(
        &mut self,
        cache_key: impl Into<String>,
        vbc1_bytes: &[u8],
        expected_sha256_hex: Option<&str>,
    ) -> Result<(), CoreError> {
        let key = cache_key.into();
        let digest = Self::verify_optional_sha256(&key, vbc1_bytes, expected_sha256_hex)?;
        self.vibe_bank.mount_vbc1(key.clone(), vbc1_bytes)?;
        self.record_journal("vibe.mounted", &key, &digest, json!({ "format": "VBC1" }))
    }

    /// Encode a mounted controller to portable `"VBC1"` bytecode.
    pub fn encode_controller_vbc1(&self, cache_key: &str) -> Result<Vec<u8>, CoreError> {
        self.vibe_bank.encode_vbc1(cache_key)
    }

    /// Invoke a metered function in a mounted `.vibe` / `"VBC1"` controller.
    pub fn call_controller(
        &mut self,
        cache_key: &str,
        fn_name: &str,
        args: &[VibeValue],
        max_steps: u64,
    ) -> Result<VibeValue, CoreError> {
        self.vibe_bank.call(cache_key, fn_name, args, max_steps)
    }

    /// Advance the 64 Hz `etalon-sim` accumulator and invoke [`CivicsSimHook::on_fixed_step`] per substep.
    pub fn step(&mut self, raw_delta_seconds: f64) -> Result<ConstructStepReport, CoreError> {
        if !raw_delta_seconds.is_finite() || raw_delta_seconds < 0.0 {
            return Err(CoreError::SimInvalidDelta(format!(
                "delta must be finite and non-negative, got {raw_delta_seconds}"
            )));
        }
        let substeps = self.sim_clock.advance(raw_delta_seconds);
        let mut civics_events_emitted = 0usize;
        let mut journal_records_appended = 0usize;
        let base_step = self.sim_clock.total_steps.saturating_sub(substeps as u64);
        for i in 0..substeps {
            let step_index = base_step + (i as u64) + 1;
            let tick = SimTickSummary {
                step_index,
                fixed_delta_s: FIXED_DELTA_SECONDS,
                elapsed_sim_time_s: (step_index as f64) * FIXED_DELTA_SECONDS,
            };
            let emitted = self.civics.on_fixed_step(tick)?;
            if emitted > 0 {
                civics_events_emitted += emitted;
                let digest = sha256_hex(format!("civics:{step_index}:{emitted}").as_bytes());
                self.record_journal(
                    "civics.step_events",
                    &format!("step/{step_index}"),
                    &digest,
                    json!({ "events": emitted }),
                )?;
                journal_records_appended += 1;
            }
        }
        Ok(ConstructStepReport {
            substeps_executed: substeps,
            total_steps: self.sim_clock.total_steps,
            elapsed_sim_time_s: self.sim_clock.elapsed_sim_time,
            interpolation_alpha: self.sim_clock.interpolation_alpha(),
            civics_events_emitted,
            journal_records_appended,
        })
    }

    pub fn hw_profile(&self) -> AnvilHwProfile { self.hw_profile }
    pub fn deck(&self) -> &CartridgeDeck { &self.deck }
    pub fn poet(&self) -> &PoetSnapshot { &self.poet }
    pub fn civics(&self) -> &C { &self.civics }
    pub fn journal(&self) -> &J { &self.journal }
    pub fn hmc_toc(&self, hmc_id: &str) -> Option<&HmcTocHandle> { self.hmc_tocs.get(hmc_id) }
    pub fn holo_asset(&self, asset_id: &str) -> Option<&MountedHolo10d> { self.holo_assets.get(asset_id) }
    pub fn q42_digest(&self, entry_key: &str) -> Option<&str> { self.q42_digests.get(entry_key).map(String::as_str) }
    pub fn controller_count(&self) -> usize { self.vibe_bank.len() }
}
