//! Local Private OPFS Field Journal & Multi-Role Persistence (`webizen.local-field-journal/v1`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Pure-Rust local-first journal enforcing `storage_scope == "local-private-opfs"` with
//! zero cloud telemetry, strict multi-role ledger isolation, deterministic JSON serialization,
//! and optional `#[cfg(target_arch = "wasm32")]` browser localStorage / OPFS helpers.

#![allow(dead_code)]

use super::civics_sim::{LifeChapterRoleState, LOCAL_PRIVATE_OPFS_SCOPE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical schema identifier for serialized private field journals.
pub const LOCAL_FIELD_JOURNAL_SCHEMA: &str = "webizen.local-field-journal/v1";

/// Browser localStorage fallback key (local-only, never transmitted).
pub const JOURNAL_LOCAL_STORAGE_KEY: &str = "webizen.open-world.local-field-journal.v1";

/// Origin Private File System (OPFS) filename for local-only persistence.
pub const JOURNAL_OPFS_FILENAME: &str = "webizen-local-field-journal.v1.json";

/// Summary payload matching `webizen:journal-update` in `schemas/open-world/bridge-events.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalUpdatePayload {
    pub discovered_places: Vec<String>,
    pub scanned_species: Vec<String>,
    pub completed_scenarios: Vec<String>,
    pub event_count: usize,
}

impl JournalUpdatePayload {
    pub fn to_event_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| {
            json!({
                "discovered_places": self.discovered_places,
                "scanned_species": self.scanned_species,
                "completed_scenarios": self.completed_scenarios,
                "event_count": self.event_count,
            })
        })
    }
}

/// Private, local-first explorer & civic-scenario journal stored strictly in browser OPFS
/// or localStorage (never uploaded to any cloud server).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocalFieldJournal {
    pub schema: String,
    pub storage_scope: String,
    #[serde(default)]
    pub discovered_places: BTreeSet<String>,
    #[serde(default)]
    pub scanned_species: BTreeSet<String>,
    #[serde(default)]
    pub completed_scenarios: BTreeSet<String>,
    #[serde(default)]
    pub role_states: BTreeMap<String, LifeChapterRoleState>,
}

impl Default for LocalFieldJournal {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalFieldJournal {
    pub fn new() -> Self {
        Self {
            schema: LOCAL_FIELD_JOURNAL_SCHEMA.to_string(),
            storage_scope: LOCAL_PRIVATE_OPFS_SCOPE.to_string(),
            discovered_places: BTreeSet::new(),
            scanned_species: BTreeSet::new(),
            completed_scenarios: BTreeSet::new(),
            role_states: BTreeMap::new(),
        }
    }

    /// Record a discovered place ID; returns `true` if newly added.
    pub fn record_place(&mut self, place_id: &str) -> bool {
        let trimmed = place_id.trim();
        if trimmed.is_empty() {
            return false;
        }
        self.discovered_places.insert(trimmed.to_string())
    }

    /// Record a scanned species taxon identifier; returns `true` if newly added.
    pub fn record_species(&mut self, taxon_id: &str) -> bool {
        let trimmed = taxon_id.trim();
        if trimmed.is_empty() {
            return false;
        }
        self.scanned_species.insert(trimmed.to_string())
    }

    /// Record a completed scenario ID; returns `true` if newly added.
    pub fn record_completed_scenario(&mut self, scenario_id: &str) -> bool {
        let trimmed = scenario_id.trim();
        if trimmed.is_empty() {
            return false;
        }
        self.completed_scenarios.insert(trimmed.to_string())
    }

    /// Store or update an isolated `LifeChapterRoleState` under `role_key`, enforcing
    /// `storage_scope == "local-private-opfs"` and schema validity.
    pub fn upsert_role_state(
        &mut self,
        role_key: impl Into<String>,
        state: LifeChapterRoleState,
    ) -> Result<(), String> {
        state.validate()?;
        let key = role_key.into();
        if key.trim().is_empty() {
            return Err("role_key must be non-empty".to_string());
        }
        self.role_states.insert(key, state);
        Ok(())
    }

    pub fn role_state(&self, role_key: &str) -> Option<&LifeChapterRoleState> {
        self.role_states.get(role_key)
    }

    pub fn role_state_mut(&mut self, role_key: &str) -> Option<&mut LifeChapterRoleState> {
        self.role_states.get_mut(role_key)
    }

    /// Total number of immutable decision events across all isolated role states.
    pub fn total_event_count(&self) -> usize {
        self.role_states
            .values()
            .map(|state| state.event_log.len())
            .sum()
    }

    /// Validate local-only privacy & schema invariants across the journal and all nested roles.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != LOCAL_FIELD_JOURNAL_SCHEMA {
            return Err(format!(
                "Unsupported journal schema '{}'; expected '{LOCAL_FIELD_JOURNAL_SCHEMA}'",
                self.schema
            ));
        }
        if self.storage_scope != LOCAL_PRIVATE_OPFS_SCOPE {
            return Err(format!(
                "Refused journal with non-local storage_scope '{}'; must be '{LOCAL_PRIVATE_OPFS_SCOPE}'",
                self.storage_scope
            ));
        }
        for (key, state) in &self.role_states {
            state
                .validate()
                .map_err(|e| format!("Invalid role_state '{key}': {e}"))?;
        }
        Ok(())
    }

    /// Serialize the journal to deterministic, human-inspectable pretty JSON for local OPFS export.
    pub fn to_json_pretty(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize LocalFieldJournal: {e}"))
    }

    /// Deserialize a journal from JSON while enforcing `storage_scope == "local-private-opfs"`.
    pub fn from_json(raw: &str) -> Result<Self, String> {
        let journal: Self = serde_json::from_str(raw)
            .map_err(|e| format!("Failed to parse LocalFieldJournal JSON: {e}"))?;
        journal.validate()?;
        Ok(journal)
    }

    /// Build the `webizen:journal-update` bridge summary payload without leaking private
    /// personal cash or LifeChapter details.
    pub fn export_summary_event(&self) -> JournalUpdatePayload {
        JournalUpdatePayload {
            discovered_places: self.discovered_places.iter().cloned().collect(),
            scanned_species: self.scanned_species.iter().cloned().collect(),
            completed_scenarios: self.completed_scenarios.iter().cloned().collect(),
            event_count: self.total_event_count(),
        }
    }

    /// Build the `webizen:journal-update` payload directly as `serde_json::Value`.
    pub fn export_summary_event_json(&self) -> Value {
        self.export_summary_event().to_event_json()
    }
}

// ---------------------------------------------------------------------------
// Optional Browser Local-Only Persistence Helpers (`wasm32` only)
// ---------------------------------------------------------------------------
#[cfg(target_arch = "wasm32")]
pub mod wasm_storage {
    use super::{LocalFieldJournal, JOURNAL_LOCAL_STORAGE_KEY, JOURNAL_OPFS_FILENAME};
    use js_sys::{Array, Function, Object, Promise, Reflect};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    fn js_err(context: &str, err: JsValue) -> String {
        format!("{context}: {:?}", err)
    }

    fn browser_local_storage() -> Result<JsValue, String> {
        let window = web_sys::window().ok_or_else(|| "window is unavailable".to_string())?;
        let storage = Reflect::get(&window, &JsValue::from_str("localStorage"))
            .map_err(|e| js_err("localStorage lookup failed", e))?;
        if storage.is_null() || storage.is_undefined() {
            return Err("window.localStorage is unavailable".to_string());
        }
        Ok(storage)
    }

    /// Persist `LocalFieldJournal` strictly into browser `window.localStorage` (local-only).
    pub fn save_to_local_storage(journal: &LocalFieldJournal) -> Result<(), String> {
        let payload = journal.to_json_pretty()?;
        let storage = browser_local_storage()?;
        let set_item = Reflect::get(&storage, &JsValue::from_str("setItem"))
            .map_err(|e| js_err("localStorage.setItem lookup failed", e))?
            .dyn_into::<Function>()
            .map_err(|_| "localStorage.setItem is not callable".to_string())?;
        set_item
            .call2(
                &storage,
                &JsValue::from_str(JOURNAL_LOCAL_STORAGE_KEY),
                &JsValue::from_str(&payload),
            )
            .map_err(|e| js_err("localStorage.setItem failed", e))?;
        Ok(())
    }

    /// Load `LocalFieldJournal` from browser `window.localStorage`, validating local-only scope.
    pub fn load_from_local_storage() -> Result<Option<LocalFieldJournal>, String> {
        let storage = browser_local_storage()?;
        let get_item = Reflect::get(&storage, &JsValue::from_str("getItem"))
            .map_err(|e| js_err("localStorage.getItem lookup failed", e))?
            .dyn_into::<Function>()
            .map_err(|_| "localStorage.getItem is not callable".to_string())?;
        let value = get_item
            .call1(&storage, &JsValue::from_str(JOURNAL_LOCAL_STORAGE_KEY))
            .map_err(|e| js_err("localStorage.getItem failed", e))?;
        match value.as_string() {
            Some(raw) if !raw.trim().is_empty() => LocalFieldJournal::from_json(&raw).map(Some),
            _ => Ok(None),
        }
    }

    async fn opfs_root_directory() -> Result<JsValue, String> {
        let window = web_sys::window().ok_or_else(|| "window is unavailable".to_string())?;
        let navigator = Reflect::get(&window, &JsValue::from_str("navigator"))
            .map_err(|e| js_err("navigator lookup failed", e))?;
        let storage = Reflect::get(&navigator, &JsValue::from_str("storage"))
            .map_err(|e| js_err("navigator.storage lookup failed", e))?;
        let get_dir = Reflect::get(&storage, &JsValue::from_str("getDirectory"))
            .map_err(|e| js_err("navigator.storage.getDirectory lookup failed", e))?
            .dyn_into::<Function>()
            .map_err(|_| "OPFS navigator.storage.getDirectory is unavailable".to_string())?;
        let promise = get_dir
            .call0(&storage)
            .map_err(|e| js_err("OPFS getDirectory call failed", e))?
            .dyn_into::<Promise>()
            .map_err(|_| "OPFS getDirectory did not return a Promise".to_string())?;
        JsFuture::from(promise)
            .await
            .map_err(|e| js_err("OPFS getDirectory rejected", e))
    }

    /// Persist `LocalFieldJournal` strictly into the browser Origin Private File System (OPFS).
    pub async fn save_to_opfs(journal: &LocalFieldJournal) -> Result<(), String> {
        let payload = journal.to_json_pretty()?;
        let root = opfs_root_directory().await?;

        let opts = Object::new();
        Reflect::set(&opts, &JsValue::from_str("create"), &JsValue::TRUE)
            .map_err(|e| js_err("OPFS options setup failed", e))?;

        let get_file = Reflect::get(&root, &JsValue::from_str("getFileHandle"))
            .map_err(|e| js_err("OPFS getFileHandle lookup failed", e))?
            .dyn_into::<Function>()
            .map_err(|_| "OPFS getFileHandle is not callable".to_string())?;
        let handle_promise = get_file
            .call2(&root, &JsValue::from_str(JOURNAL_OPFS_FILENAME), &opts)
            .map_err(|e| js_err("OPFS getFileHandle call failed", e))?
            .dyn_into::<Promise>()
            .map_err(|_| "OPFS getFileHandle did not return a Promise".to_string())?;
        let file_handle = JsFuture::from(handle_promise)
            .await
            .map_err(|e| js_err("OPFS getFileHandle rejected", e))?;

        let create_writable = Reflect::get(&file_handle, &JsValue::from_str("createWritable"))
            .map_err(|e| js_err("OPFS createWritable lookup failed", e))?
            .dyn_into::<Function>()
            .map_err(|_| "OPFS createWritable is not callable".to_string())?;
        let writable_promise = create_writable
            .call0(&file_handle)
            .map_err(|e| js_err("OPFS createWritable call failed", e))?
            .dyn_into::<Promise>()
            .map_err(|_| "OPFS createWritable did not return a Promise".to_string())?;
        let writable = JsFuture::from(writable_promise)
            .await
            .map_err(|e| js_err("OPFS createWritable rejected", e))?;

        let write_fn = Reflect::get(&writable, &JsValue::from_str("write"))
            .map_err(|e| js_err("OPFS writable.write lookup failed", e))?
            .dyn_into::<Function>()
            .map_err(|_| "OPFS writable.write is not callable".to_string())?;
        let write_promise = write_fn
            .call1(&writable, &JsValue::from_str(&payload))
            .map_err(|e| js_err("OPFS writable.write call failed", e))?
            .dyn_into::<Promise>()
            .map_err(|_| "OPFS writable.write did not return a Promise".to_string())?;
        JsFuture::from(write_promise)
            .await
            .map_err(|e| js_err("OPFS writable.write rejected", e))?;

        let close_fn = Reflect::get(&writable, &JsValue::from_str("close"))
            .map_err(|e| js_err("OPFS writable.close lookup failed", e))?
            .dyn_into::<Function>()
            .map_err(|_| "OPFS writable.close is not callable".to_string())?;
        let close_promise = close_fn
            .call0(&writable)
            .map_err(|e| js_err("OPFS writable.close call failed", e))?
            .dyn_into::<Promise>()
            .map_err(|_| "OPFS writable.close did not return a Promise".to_string())?;
        JsFuture::from(close_promise)
            .await
            .map_err(|e| js_err("OPFS writable.close rejected", e))?;

        Ok(())
    }

    /// Load `LocalFieldJournal` from browser OPFS; returns `Ok(None)` if no local journal exists yet.
    pub async fn load_from_opfs() -> Result<Option<LocalFieldJournal>, String> {
        let root = opfs_root_directory().await?;
        let get_file = Reflect::get(&root, &JsValue::from_str("getFileHandle"))
            .map_err(|e| js_err("OPFS getFileHandle lookup failed", e))?
            .dyn_into::<Function>()
            .map_err(|_| "OPFS getFileHandle is not callable".to_string())?;
        let args = Array::of1(&JsValue::from_str(JOURNAL_OPFS_FILENAME));
        let handle_promise = match Reflect::apply(&get_file, &root, &args) {
            Ok(v) => v
                .dyn_into::<Promise>()
                .map_err(|_| "OPFS getFileHandle did not return a Promise".to_string())?,
            Err(_) => return Ok(None),
        };
        let file_handle = match JsFuture::from(handle_promise).await {
            Ok(h) => h,
            Err(_) => return Ok(None),
        };

        let get_blob = Reflect::get(&file_handle, &JsValue::from_str("getFile"))
            .map_err(|e| js_err("OPFS getFile lookup failed", e))?
            .dyn_into::<Function>()
            .map_err(|_| "OPFS getFile is not callable".to_string())?;
        let file_promise = get_blob
            .call0(&file_handle)
            .map_err(|e| js_err("OPFS getFile call failed", e))?
            .dyn_into::<Promise>()
            .map_err(|_| "OPFS getFile did not return a Promise".to_string())?;
        let file = JsFuture::from(file_promise)
            .await
            .map_err(|e| js_err("OPFS getFile rejected", e))?;

        let text_fn = Reflect::get(&file, &JsValue::from_str("text"))
            .map_err(|e| js_err("OPFS file.text lookup failed", e))?
            .dyn_into::<Function>()
            .map_err(|_| "OPFS file.text is not callable".to_string())?;
        let text_promise = text_fn
            .call0(&file)
            .map_err(|e| js_err("OPFS file.text call failed", e))?
            .dyn_into::<Promise>()
            .map_err(|_| "OPFS file.text did not return a Promise".to_string())?;
        let text_js = JsFuture::from(text_promise)
            .await
            .map_err(|e| js_err("OPFS file.text rejected", e))?;

        match text_js.as_string() {
            Some(raw) if !raw.trim().is_empty() => LocalFieldJournal::from_json(&raw).map(Some),
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::activity::WorldPack;
    use super::super::civics_sim::evaluate_decision;

    fn load_civics_pack() -> WorldPack {
        let pack_file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/ewm/packs/civics-welfare/pack.json");
        let raw = std::fs::read_to_string(&pack_file)
            .expect("failed reading real civics-welfare/pack.json");
        WorldPack::from_json(&raw).expect("failed parsing real civics-welfare/pack.json")
    }

    #[test]
    fn discovery_and_species_recording_deduplicates_and_ignores_blank_entries() {
        let mut journal = LocalFieldJournal::new();
        assert_eq!(journal.storage_scope, LOCAL_PRIVATE_OPFS_SCOPE);

        assert!(journal.record_place("community-grounds"));
        assert!(!journal.record_place("community-grounds"));
        assert!(!journal.record_place("   "));
        assert!(journal.record_place("cotter-bend-campground"));

        assert!(journal.record_species("did:q42:taxon:eucalyptus-camaldulensis"));
        assert!(!journal.record_species("did:q42:taxon:eucalyptus-camaldulensis"));
        assert!(journal.record_species("did:q42:taxon:ornithorhynchus-anatinus"));

        assert!(journal.record_completed_scenario("walkabout-first-week"));
        assert!(!journal.record_completed_scenario("walkabout-first-week"));

        assert_eq!(journal.discovered_places.len(), 2);
        assert_eq!(journal.scanned_species.len(), 2);
        assert_eq!(journal.completed_scenarios.len(), 1);
    }

    #[test]
    fn multi_role_states_remain_strictly_isolated_inside_journal() {
        let pack = load_civics_pack();
        let mut journal = LocalFieldJournal::new();

        let person_role = pack.role("person-rebuilding").unwrap();
        let officer_role = pack.role("council-officer").unwrap();

        let mut person_state = LifeChapterRoleState::from_pack_role(
            "local-person",
            person_role,
            "2026-12-02T09:00:00Z",
        );
        let mut officer_state = LifeChapterRoleState::from_pack_role(
            "local-officer",
            officer_role,
            "2026-12-02T09:00:00Z",
        );

        evaluate_decision(
            &mut person_state,
            &pack,
            "walkabout-first-week",
            "choose-rig",
            "rig-passat-jayco",
            "2026-12-02T09:05:00Z",
        );
        evaluate_decision(
            &mut officer_state,
            &pack,
            "council-ground-determination",
            "grant-determination",
            "approve-full-hub",
            "2026-12-02T09:10:00Z",
        );

        journal
            .upsert_role_state("civics-welfare:person-rebuilding", person_state)
            .unwrap();
        journal
            .upsert_role_state("civics-welfare:council-officer", officer_state)
            .unwrap();

        let p = journal
            .role_state("civics-welfare:person-rebuilding")
            .unwrap();
        let o = journal
            .role_state("civics-welfare:council-officer")
            .unwrap();

        assert_eq!(p.ledgers.person.cash_aud, 950.0);
        assert_eq!(p.ledgers.project.council_capex_remaining_aud, 1_850_000.0);
        assert_eq!(o.ledgers.person.cash_aud, 6400.0);
        assert_eq!(o.ledgers.project.council_capex_remaining_aud, 400_000.0);
        assert_eq!(journal.total_event_count(), 2);
    }

    #[test]
    fn json_pretty_round_trip_preserves_full_journal_and_role_ledgers() {
        let pack = load_civics_pack();
        let mut journal = LocalFieldJournal::new();
        journal.record_place("woodland-camp");
        journal.record_species("did:q42:taxon:vombatus-ursinus");
        journal.record_completed_scenario("walkabout-first-week");

        let mut role_state = LifeChapterRoleState::from_pack_role(
            "local-steward",
            pack.role("community-steward").unwrap(),
            "2026-12-02T10:00:00Z",
        );
        evaluate_decision(
            &mut role_state,
            &pack,
            "steward-microgrid-repair",
            "microgrid-contract",
            "renegotiate-scope",
            "2026-12-02T10:05:00Z",
        );
        journal
            .upsert_role_state("civics-welfare:community-steward", role_state)
            .unwrap();

        let serialized = journal.to_json_pretty().unwrap();
        let restored = LocalFieldJournal::from_json(&serialized).unwrap();
        assert_eq!(restored, journal);
    }

    #[test]
    fn enforces_local_private_opfs_storage_scope_and_rejects_cloud_scope() {
        let mut journal = LocalFieldJournal::new();
        journal.storage_scope = "cloud-sync".to_string();
        assert!(journal.to_json_pretty().is_err());

        let cloud_json = serde_json::to_string(&journal).unwrap();
        let err = LocalFieldJournal::from_json(&cloud_json).unwrap_err();
        assert!(err.contains(LOCAL_PRIVATE_OPFS_SCOPE));

        let pack = load_civics_pack();
        let mut bad_role = LifeChapterRoleState::from_pack_role(
            "local-person",
            pack.role("person-rebuilding").unwrap(),
            "2026-12-02T10:00:00Z",
        );
        bad_role.storage_scope = "remote-telemetry".to_string();
        let mut clean_journal = LocalFieldJournal::new();
        assert!(clean_journal
            .upsert_role_state("bad-role", bad_role)
            .is_err());
    }

    #[test]
    fn export_summary_event_matches_webizen_journal_update_bridge_contract() {
        let pack = load_civics_pack();
        let mut journal = LocalFieldJournal::new();
        journal.record_place("stromlo-gateway");
        journal.record_place("community-grounds");
        journal.record_species("did:q42:taxon:eucalyptus-melliodora");
        journal.record_completed_scenario("council-ground-determination");

        let mut officer = LifeChapterRoleState::from_pack_role(
            "local-officer",
            pack.role("council-officer").unwrap(),
            "2026-12-02T11:00:00Z",
        );
        evaluate_decision(
            &mut officer,
            &pack,
            "council-ground-determination",
            "review-evidence",
            "admit-separated-series",
            "2026-12-02T11:02:00Z",
        );
        journal
            .upsert_role_state("civics-welfare:council-officer", officer)
            .unwrap();

        let payload = journal.export_summary_event_json();
        assert_eq!(
            payload["discovered_places"],
            json!(["community-grounds", "stromlo-gateway"])
        );
        assert_eq!(
            payload["scanned_species"],
            json!(["did:q42:taxon:eucalyptus-melliodora"])
        );
        assert_eq!(
            payload["completed_scenarios"],
            json!(["council-ground-determination"])
        );
        assert_eq!(payload["event_count"], 1);
        // Must NOT expose private personal cash or role_states inside the summary event.
        assert!(payload.get("role_states").is_none());
        assert!(payload.get("ledgers").is_none());
    }
}
