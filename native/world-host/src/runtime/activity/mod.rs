//! Composable Semantic World-Pack (`webizen.world-pack/v1`) Registry & Trigger Engine.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Pure-Rust, zero-hardcoded-story world-pack loader, registry, and spatial/state
//! trigger evaluator. All scenario IDs, station coordinates, roles, and choices are
//! driven strictly by declarative `world-pack/v1` JSON documents.

#![allow(dead_code)]

mod pack;
mod registry;
mod types;

#[cfg(test)]
mod tests;

pub use pack::WorldPack;
#[cfg(not(target_arch = "wasm32"))]
pub use pack::{evaluate_station_gate, ActivityStateUpdate, StationGateStatus};
pub use registry::WorldPackRegistry;
pub use types::{
    CertaintyLevel, ConsequenceDimension, ConsequenceScope, LogicGate, PackRoleRef,
    RolePerspective, ScenarioChoice, WORLD_PACK_SCHEMA,
};
#[cfg(not(target_arch = "wasm32"))]
pub use types::{
    ArtifactRef, PackArtifacts, PackCategory, PackProvenance, PackScenario, PackStation,
    RoleInitialLedger, ScenarioMode, ScenarioNode, ScenarioTrigger, ScenarioTriggerKind,
    PARKED_MAX_SPEED_KMH,
};
