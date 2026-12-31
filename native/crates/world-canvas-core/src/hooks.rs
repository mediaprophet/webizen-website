// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Host-injectable `CivicsSim` and `.q42j` local-private journal hooks.

use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Canonical local-only storage scope enforced for `.q42j` journal records.
pub const LOCAL_Q42J_STORAGE_SCOPE: &str = "local-private-opfs";
/// Canonical schema identifier for `.q42j` journal entries emitted by `ConstructRuntimeCore`.
pub const Q42J_RECORD_SCHEMA: &str = "webizen.q42j-journal-entry/v1";

/// Deterministic summary of a single 64 Hz fixed simulation substep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimTickSummary {
    pub step_index: u64,
    pub fixed_delta_s: f64,
    pub elapsed_sim_time_s: f64,
}

/// Summary returned by [`crate::ConstructRuntimeCore::step`].
#[derive(Clone, Debug, PartialEq)]
pub struct ConstructStepReport {
    pub substeps_executed: usize,
    pub total_steps: u64,
    pub elapsed_sim_time_s: f64,
    pub interpolation_alpha: f32,
    pub civics_events_emitted: usize,
    pub journal_records_appended: usize,
}

/// Append-only `.q42j` evidentiary journal record bound to `local-private-opfs`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Q42jRecord {
    pub schema: String,
    pub storage_scope: String,
    pub seq: u64,
    pub sim_step: u64,
    pub kind: String,
    pub subject: String,
    pub payload_sha256: String,
    pub detail: Value,
}

/// Hook invoked once per 64 Hz fixed simulation substep for `CivicsSim` integration.
pub trait CivicsSimHook {
    /// Advance civics rules / budgets for one exact `1/64 s` step.
    /// Returns the number of discrete civics events emitted during this substep.
    fn on_fixed_step(&mut self, tick: SimTickSummary) -> Result<usize, CoreError>;

    /// Total discrete civics events observed by this hook.
    fn event_count(&self) -> u64;
}

/// Hook persisting append-only `.q42j` journal records (local-private, zero cloud egress).
pub trait JournalHook {
    fn append(&mut self, record: Q42jRecord) -> Result<(), CoreError>;
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Default no-op `CivicsSimHook` for headless geometry/container hosts.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopCivicsSimHook {
    events: u64,
}

impl CivicsSimHook for NoopCivicsSimHook {
    fn on_fixed_step(&mut self, _tick: SimTickSummary) -> Result<usize, CoreError> {
        Ok(0)
    }

    fn event_count(&self) -> u64 {
        self.events
    }
}

/// Default in-memory `.q42j` journal enforcing `local-private-opfs` scope and monotonic sequence.
#[derive(Clone, Debug)]
pub struct LocalQ42jJournal {
    storage_scope: String,
    records: Vec<Q42jRecord>,
}

impl Default for LocalQ42jJournal {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalQ42jJournal {
    pub fn new() -> Self {
        Self {
            storage_scope: LOCAL_Q42J_STORAGE_SCOPE.to_string(),
            records: Vec::new(),
        }
    }

    pub fn records(&self) -> &[Q42jRecord] {
        &self.records
    }

    /// Encode the journal as UTF-8 NDJSON (`.q42j`) preserving non-ASCII text directly.
    pub fn to_q42j_ndjson(&self) -> Result<String, CoreError> {
        let mut out = String::new();
        for rec in &self.records {
            let line = serde_json::to_string(rec)
                .map_err(|e| CoreError::Journal(format!("serialize q42j record: {e}")))?;
            out.push_str(&line);
            out.push('\n');
        }
        Ok(out)
    }
}

impl JournalHook for LocalQ42jJournal {
    fn append(&mut self, record: Q42jRecord) -> Result<(), CoreError> {
        if record.schema != Q42J_RECORD_SCHEMA {
            return Err(CoreError::Journal(format!(
                "unsupported q42j schema '{}'",
                record.schema
            )));
        }
        if record.storage_scope != self.storage_scope {
            return Err(CoreError::Journal(format!(
                "refusing non-local storage_scope '{}' (expected '{}')",
                record.storage_scope, self.storage_scope
            )));
        }
        let expected_seq = self.records.last().map_or(1, |r| r.seq + 1);
        if record.seq != expected_seq {
            return Err(CoreError::Journal(format!(
                "non-monotonic q42j seq {} (expected {expected_seq})",
                record.seq
            )));
        }
        self.records.push(record);
        Ok(())
    }

    fn len(&self) -> usize {
        self.records.len()
    }
}
