// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! LocalFieldJournal data model, validation, and summary event serialization.

use super::super::civics_sim::{LifeChapterRoleState, LOCAL_PRIVATE_OPFS_SCOPE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical schema identifier for serialized private field journals.
pub const LOCAL_FIELD_JOURNAL_SCHEMA: &str = "webizen.local-field-journal/v1";

/// Browser localStorage fallback key (local-only, never transmitted).
pub const JOURNAL_LOCAL_STORAGE_KEY: &str = "webizen.open-world.local-field-journal.v1";

/// Origin Private File System (OPFS) filename for local-only persistence.
pub const JOURNAL_OPFS_FILENAME: &str = "webizen-local-field-journal.v1.q42.yaml";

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
    #[serde(rename = "@context", default, skip_serializing_if = "Option::is_none")]
    pub context: Option<Value>,
    #[serde(rename = "@id", default, skip_serializing_if = "Option::is_none")]
    pub iri: Option<String>,
    #[serde(rename = "@type", default, skip_serializing_if = "Option::is_none")]
    pub rdf_type: Option<Value>,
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
            context: Some(json!({
                "@vocab": "https://ns.civics.au/qualiadb/core#",
                "qdb": "https://ns.civics.au/qualiadb/core#",
                "webizen": "https://ns.civics.au/webizen/fiduciary#",
                "hro": "https://ns.civics.au/human-rights-odrl#",
                "xsd": "http://www.w3.org/2001/XMLSchema#"
            })),
            iri: Some("urn:qualia:local-field-journal:v1".into()),
            rdf_type: Some(json!(["HypermediaDocument", "webizen:LocalFieldJournal"])),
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

    /// Serialize the journal to canonical `%YAML 1.2` `yaml-ld-q42` text for local OPFS export.
    pub fn to_yaml_ld_pretty(&self) -> Result<String, String> {
        self.validate()?;
        let env = serde_json::to_value(self)
            .map_err(|e| format!("Failed converting LocalFieldJournal to Value: {e}"))?;
        webizen_cartridge::validate_yaml_ld_q42_envelope(&env)?;
        webizen_cartridge::encode_yaml_value(self)
            .map_err(|e| format!("Failed to encode LocalFieldJournal YAML-LD: {e}"))
    }

    /// Deserialize a journal from `yaml-ld-q42` while enforcing WCTS-0013 envelope and `storage_scope == "local-private-opfs"`.
    pub fn from_yaml_ld(raw: &str) -> Result<Self, String> {
        let env: Value = webizen_cartridge::parse_yaml_value(raw.as_bytes())
            .map_err(|e| format!("Failed to parse LocalFieldJournal YAML-LD: {e}"))?;
        webizen_cartridge::validate_yaml_ld_q42_envelope(&env)?;
        let journal: Self = serde_json::from_value(env)
            .map_err(|e| format!("Failed to decode LocalFieldJournal YAML-LD schema: {e}"))?;
        journal.validate()?;
        Ok(journal)
    }

    /// Serialize the journal to deterministic, human-inspectable pretty JSON for local compatibility tests.
    #[cfg(test)]
    pub fn to_json_pretty(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize LocalFieldJournal: {e}"))
    }

    /// Deserialize a journal from JSON while enforcing `storage_scope == "local-private-opfs"`.
    #[cfg(test)]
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
