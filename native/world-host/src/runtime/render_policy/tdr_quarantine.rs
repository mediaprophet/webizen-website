// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Automatic GPU TDR watchdog quarantine registry keyed by graph hash and origin.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Default consecutive fault threshold before quarantining a graph.
pub const DEFAULT_TDR_FAULT_THRESHOLD: u32 = 2;

/// Default sliding window (ms) in which faults accumulate toward quarantine.
pub const DEFAULT_TDR_FAULT_WINDOW_MS: u64 = 60_000;

/// Default quarantine duration (ms) forcing built-in Layer-1 fallback.
pub const DEFAULT_TDR_QUARANTINE_DURATION_MS: u64 = 300_000;

/// Hard upper bound on entries retained in [`TdrQuarantineRegistry`].
pub const MAX_TDR_REGISTRY_ENTRIES: usize = 256;

/// GPU fault classification triggering watchdog accounting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TdrFaultReason {
    DeviceLost,
    CompileTimeout,
    BudgetExceeded,
    OutOfBoundsValidation,
}

/// Per-graph fault and quarantine state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TdrEntry {
    pub graph_hash: [u8; 32],
    pub origin_id: u64,
    pub consecutive_faults: u32,
    pub window_start_unix_ms: u64,
    pub last_fault_unix_ms: u64,
    pub quarantined_until_unix_ms: Option<u64>,
    pub last_reason: TdrFaultReason,
    pub last_seen_seq: u64,
}

/// Quarantine threshold and retention configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TdrQuarantinePolicy {
    pub fault_threshold: u32,
    pub fault_window_ms: u64,
    pub quarantine_duration_ms: u64,
    pub immediate_quarantine_on_device_lost: bool,
    pub max_entries: usize,
}

impl Default for TdrQuarantinePolicy {
    fn default() -> Self {
        Self {
            fault_threshold: DEFAULT_TDR_FAULT_THRESHOLD,
            fault_window_ms: DEFAULT_TDR_FAULT_WINDOW_MS,
            quarantine_duration_ms: DEFAULT_TDR_QUARANTINE_DURATION_MS,
            immediate_quarantine_on_device_lost: true,
            max_entries: MAX_TDR_REGISTRY_ENTRIES,
        }
    }
}

/// Bounded ring registry quarantining misbehaving third-party GPU graphs without
/// crashing the active realm. Entries are keyed by `(origin_id, graph_hash)` so
/// one origin can never overwrite or clear another origin's quarantine record.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TdrQuarantineRegistry {
    policy: TdrQuarantinePolicy,
    entries: BTreeMap<(u64, [u8; 32]), TdrEntry>,
    next_seq: u64,
}

impl TdrQuarantineRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_policy(mut policy: TdrQuarantinePolicy) -> Self {
        policy.fault_threshold = policy.fault_threshold.max(1);
        policy.max_entries = policy.max_entries.clamp(1, MAX_TDR_REGISTRY_ENTRIES);
        Self {
            policy,
            entries: BTreeMap::new(),
            next_seq: 0,
        }
    }

    #[must_use]
    pub fn policy(&self) -> TdrQuarantinePolicy {
        self.policy
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub fn entry_for_origin(&self, origin_id: u64, graph_hash: &[u8; 32]) -> Option<&TdrEntry> {
        self.entries.get(&(origin_id, *graph_hash))
    }

    /// Returns the most relevant entry for `graph_hash` across origins (preferring
    /// any entry with the latest sequence timestamp).
    #[must_use]
    pub fn entry(&self, graph_hash: &[u8; 32]) -> Option<&TdrEntry> {
        self.entries
            .iter()
            .filter(|((_, h), _)| h == graph_hash)
            .max_by_key(|(_, e)| (e.quarantined_until_unix_ms.is_some(), e.last_seen_seq))
            .map(|(_, e)| e)
    }

    /// Returns `true` while `(origin_id, graph_hash)` is actively quarantined at `now_ms`.
    #[must_use]
    pub fn is_quarantined_for_origin(
        &self,
        origin_id: u64,
        graph_hash: &[u8; 32],
        now_ms: u64,
    ) -> bool {
        self.entries
            .get(&(origin_id, *graph_hash))
            .and_then(|e| e.quarantined_until_unix_ms)
            .is_some_and(|until| now_ms < until)
    }

    /// Returns `true` while any origin has `graph_hash` actively quarantined at `now_ms`.
    #[must_use]
    pub fn is_quarantined(&self, graph_hash: &[u8; 32], now_ms: u64) -> bool {
        self.entries
            .iter()
            .filter(|((_, h), _)| h == graph_hash)
            .any(|(_, e)| e.quarantined_until_unix_ms.is_some_and(|until| now_ms < until))
    }

    /// Record a GPU fault for `(origin_id, graph_hash)`. Returns `true` if quarantined.
    pub fn record_fault(
        &mut self,
        graph_hash: [u8; 32],
        origin_id: u64,
        reason: TdrFaultReason,
        now_ms: u64,
    ) -> bool {
        self.next_seq = self.next_seq.wrapping_add(1);
        let seq = self.next_seq;
        let max_entries = self.policy.max_entries.clamp(1, MAX_TDR_REGISTRY_ENTRIES);
        let threshold = self.policy.fault_threshold.max(1);
        let duration = self.policy.quarantine_duration_ms;
        let window = self.policy.fault_window_ms;
        let immediate_dev_lost =
            self.policy.immediate_quarantine_on_device_lost && reason == TdrFaultReason::DeviceLost;
        let key = (origin_id, graph_hash);

        if !self.entries.contains_key(&key) && self.entries.len() >= max_entries {
            self.evict_oldest(now_ms);
        }

        let entry = self.entries.entry(key).or_insert(TdrEntry {
            graph_hash,
            origin_id,
            consecutive_faults: 0,
            window_start_unix_ms: now_ms,
            last_fault_unix_ms: now_ms,
            quarantined_until_unix_ms: None,
            last_reason: reason,
            last_seen_seq: seq,
        });

        let actively_quarantined = entry
            .quarantined_until_unix_ms
            .is_some_and(|until| now_ms < until);
        let within_window = now_ms.saturating_sub(entry.window_start_unix_ms) <= window;

        entry.last_fault_unix_ms = now_ms;
        entry.last_reason = reason;
        entry.last_seen_seq = seq;

        if actively_quarantined {
            entry.consecutive_faults = entry.consecutive_faults.saturating_add(1);
            let extended = now_ms.saturating_add(duration);
            entry.quarantined_until_unix_ms = Some(
                entry
                    .quarantined_until_unix_ms
                    .map_or(extended, |prev| prev.max(extended)),
            );
            return true;
        }

        if within_window {
            entry.consecutive_faults = entry.consecutive_faults.saturating_add(1);
        } else {
            entry.window_start_unix_ms = now_ms;
            entry.consecutive_faults = 1;
            entry.quarantined_until_unix_ms = None;
        }

        if immediate_dev_lost || entry.consecutive_faults >= threshold {
            entry.quarantined_until_unix_ms = Some(now_ms.saturating_add(duration));
            true
        } else {
            false
        }
    }

    /// Clear fault tracking for `(origin_id, graph_hash)` once any active quarantine expired.
    pub fn record_success_for_origin(
        &mut self,
        origin_id: u64,
        graph_hash: &[u8; 32],
        now_ms: u64,
    ) {
        let key = (origin_id, *graph_hash);
        let can_clear = self.entries.get(&key).is_some_and(|e| {
            e.quarantined_until_unix_ms
                .map_or(true, |until| now_ms >= until)
        });
        if can_clear {
            self.entries.remove(&key);
        }
    }

    /// Clear fault tracking for all non-quarantined/expired entries matching `graph_hash`.
    pub fn record_success(&mut self, graph_hash: &[u8; 32], now_ms: u64) {
        self.entries.retain(|(_, h), e| {
            if h != graph_hash {
                return true;
            }
            e.quarantined_until_unix_ms.is_some_and(|until| now_ms < until)
        });
    }

    /// Clear all quarantine records belonging strictly to `origin_id`, returning removed count.
    pub fn clear_origin(&mut self, origin_id: u64) -> usize {
        let before = self.entries.len();
        self.entries.retain(|(oid, _), _| *oid != origin_id);
        before.saturating_sub(self.entries.len())
    }

    /// Drop entries whose quarantine expired or whose fault window elapsed cleanly.
    pub fn prune_expired(&mut self, now_ms: u64) -> usize {
        let window = self.policy.fault_window_ms;
        let before = self.entries.len();
        self.entries.retain(|_, e| match e.quarantined_until_unix_ms {
            Some(until) => now_ms < until,
            None => now_ms.saturating_sub(e.window_start_unix_ms) <= window,
        });
        before.saturating_sub(self.entries.len())
    }

    /// Prefer evicting expired or non-quarantined entries before actively quarantined ones.
    fn evict_oldest(&mut self, now_ms: u64) {
        let oldest_key = self
            .entries
            .iter()
            .min_by_key(|(_, e)| {
                let active = e
                    .quarantined_until_unix_ms
                    .is_some_and(|until| now_ms < until);
                (active, e.last_fault_unix_ms, e.last_seen_seq)
            })
            .map(|(k, _)| *k);
        if let Some(key) = oldest_key {
            self.entries.remove(&key);
        }
    }
}
