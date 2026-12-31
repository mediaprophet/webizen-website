// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Multi-Role Budget, Deontic Authority & Deterministic Decision Engine (`life-chapter-role/v1`).
//!
//! Pure-Rust, deterministic, non-violent decision evaluator and event-sourced replay engine.
//! Keeps Person, Community, and Project ledgers strictly separated and forbids any
//! morality or human-worth score.

mod effects;
mod engine;
mod ledgers;
mod replay;
#[cfg(test)]
mod tests;

pub use engine::evaluate_decision;
pub use ledgers::{DecisionReceipt, LifeChapterRoleState, LOCAL_PRIVATE_OPFS_SCOPE};
#[cfg(not(target_arch = "wasm32"))]
pub use ledgers::{
    Commitment, CommitmentStatus, CommunityLedger, DecisionEventRecord, DecisionVerdict,
    GroundStatus, LifeChapter, PersonLedger, ProjectLedger, ShelterStatus, ThreeScopeLedgers,
    LIFE_CHAPTER_ROLE_SCHEMA, RULE_DEONTIC_ROLE_AUTHORITY, RULE_LINEAR_BUDGET_GUARD,
    RULE_NON_VIOLENT_INVARIANT, RULE_SHACL_STRUCTURAL,
};
#[cfg(not(target_arch = "wasm32"))]
pub use replay::replay_event_log;
