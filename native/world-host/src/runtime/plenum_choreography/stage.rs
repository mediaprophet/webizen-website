//! Portable topological stage marks, SHACL role casting, and attention/proxemics solver.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::plenum_world::WorldPos64;
use super::safety_gate::{ObserverModality, GAZE_TURN_TAKING_LEAD_MS};
use serde::{Deserialize, Serialize};

/// Portable topological stage mark resolved against any local terrain/zone geometry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TopologicalStageMark {
    pub role_iri: String,
    pub required_capabilities: Vec<String>,
    pub relative_distance_m: f64,
    pub relative_bearing_rad: f64,
    pub requires_water_edge: bool,
    pub requires_high_bank: bool,
}

/// Local terrain zone anchor used to resolve portable topological stage marks identically
/// across distinct geographic zones (e.g., Cotter Riverbank vs. Murray Floodplain).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerrainZoneContext {
    pub zone_id: String,
    pub stage_origin: WorldPos64,
    pub observer_yaw_rad: f64,
    pub water_edge_anchor: Option<WorldPos64>,
    pub high_bank_elevation_m: f64,
}

/// Resolve a relative stage mark to a concrete world coordinate around an observer/anchor.
pub fn resolve_topological_stage_mark(
    stage_origin: WorldPos64,
    observer_yaw_rad: f64,
    mark: &TopologicalStageMark,
) -> WorldPos64 {
    let angle = observer_yaw_rad + mark.relative_bearing_rad;
    WorldPos64::new(
        stage_origin.x + mark.relative_distance_m * angle.sin(),
        stage_origin.y + if mark.requires_high_bank { 1.8 } else { 0.0 },
        stage_origin.z + mark.relative_distance_m * angle.cos(),
    )
}

/// Resolve a portable `TopologicalStageMark` against a concrete `TerrainZoneContext`.
/// Anchors to `water_edge_anchor` when `requires_water_edge` is set and elevates by
/// `high_bank_elevation_m` when `requires_high_bank` is set.
pub fn resolve_stage_mark_in_zone(
    zone: &TerrainZoneContext,
    mark: &TopologicalStageMark,
) -> WorldPos64 {
    let base_origin = if mark.requires_water_edge {
        zone.water_edge_anchor.unwrap_or(zone.stage_origin)
    } else {
        zone.stage_origin
    };
    let angle = zone.observer_yaw_rad + mark.relative_bearing_rad;
    let y_offset = if mark.requires_high_bank {
        zone.high_bank_elevation_m
    } else {
        0.0
    };
    WorldPos64::new(
        base_origin.x + mark.relative_distance_m * angle.sin(),
        base_origin.y + y_offset,
        base_origin.z + mark.relative_distance_m * angle.cos(),
    )
}

/// Match a candidate entity's SHACL capabilities against a semantic role's required capabilities.
pub fn shacl_role_matches(required_caps: &[String], entity_caps: &[String]) -> bool {
    required_caps
        .iter()
        .all(|req| entity_caps.iter().any(|have| have == req))
}

/// Attention, Sightline & Proxemics Solver output feeding `GpuJointMotorPair` additive IK.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProxemicsAttentionPose {
    pub step_back_m: f64,
    pub head_look_yaw_rad: f64,
    pub cue_next_speaker_gaze: bool,
}

pub fn solve_attention_and_proxemics(
    actor_pos: WorldPos64,
    observer_pos: WorldPos64,
    personal_space_m: f64,
    qac_remaining_ms: f64,
) -> ProxemicsAttentionPose {
    let dx = observer_pos.x - actor_pos.x;
    let dz = observer_pos.z - actor_pos.z;
    let dist = dx.hypot(dz);
    let step_back_m = if dist < personal_space_m {
        (personal_space_m - dist).clamp(0.0, 1.5)
    } else {
        0.0
    };
    ProxemicsAttentionPose {
        step_back_m,
        head_look_yaw_rad: dx.atan2(dz),
        cue_next_speaker_gaze: qac_remaining_ms <= GAZE_TURN_TAKING_LEAD_MS && qac_remaining_ms > 0.0,
    }
}

/// Modality-aware Attention & Proxemics solver feeding `GpuJointMotorPair` additive IK.
/// In `GhostWitness` modality, the actor neither yields personal space nor gazes at the unseen
/// observer (retaining `actor_default_yaw_rad`), while preserving `<= 200 ms` turn-taking gaze cues.
pub fn solve_attention_and_proxemics_for_modality(
    actor_pos: WorldPos64,
    actor_default_yaw_rad: f64,
    observer_pos: WorldPos64,
    personal_space_m: f64,
    qac_remaining_ms: f64,
    modality: ObserverModality,
) -> ProxemicsAttentionPose {
    if !modality.actors_acknowledge_observer() {
        return ProxemicsAttentionPose {
            step_back_m: 0.0,
            head_look_yaw_rad: actor_default_yaw_rad,
            cue_next_speaker_gaze: qac_remaining_ms <= GAZE_TURN_TAKING_LEAD_MS
                && qac_remaining_ms > 0.0,
        };
    }
    solve_attention_and_proxemics(actor_pos, observer_pos, personal_space_m, qac_remaining_ms)
}
