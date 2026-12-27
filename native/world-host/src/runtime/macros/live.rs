// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! `Live` macro runtime struct and group/pose/query accessors.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[cfg(target_arch = "wasm32")]
use super::biosphere::{
    flora_wind_sway_offset, step_fauna_behavioral_loop, FaunaLoopActor, FaunaLoopStep,
    FloraWindConfig,
};
use super::steer::parked_within_radius;
use super::types::{Action, Group, Norm, Stage, LOGIC_SCHEMA, MAX_GROUPS, MAX_NORMS, MAX_STAGES};
use qualia_core_db::q_hash;
use serde_json::{json, Value};
use vibe::animation::AnimationFamily;

#[derive(Clone)]
pub struct Live {
    pub(super) groups: [Group; MAX_GROUPS],
    pub(super) group_ids: [String; MAX_GROUPS],
    pub(super) prefixes: [String; MAX_GROUPS],
    pub(super) group_labels: [String; MAX_GROUPS],
    pub(super) group_n: usize,
    pub(super) stages: [Stage; MAX_STAGES],
    pub(super) stage_n: usize,
    pub(super) norms: [Norm; MAX_NORMS],
    pub(super) norm_n: usize,
    pub(super) actions: Vec<Action>,
    pub(super) poses: [f32; MAX_GROUPS],
    pub(super) goals: [f32; MAX_GROUPS],
    pub(super) clocks: [f32; MAX_GROUPS],
    pub(super) folds: [f32; MAX_GROUPS],
    pub(super) fold_goals: [f32; MAX_GROUPS],
    pub(super) fold_clocks: [f32; MAX_GROUPS],
    pub(super) travel_from: [f32; 3],
    pub(super) travel_to: [f32; 3],
    pub(super) parked: [[f32; 3]; MAX_GROUPS],
    pub(super) pose_travel: f32,
    pub(super) clock_travel: f32,
    pub(super) origin: [f32; 3],
    pub(super) family: AnimationFamily,
    pub(super) preset: String,
    pub(super) party: u64,
    pub(super) contract: u64,
    pub(super) seq_hash: u64,
    pub(super) topic: u64,
    pub(super) travel_action: u64,
    pub(super) gate_group: usize,
    pub(super) hitch_anchor: usize,
    pub(super) follow_event: u64,
    pub(super) panel_label: String,
    pub(super) forbid_message: String,
    pub(super) travel_message: String,
    pub(super) travel_message_hitched: String,
    pub(super) travel_message_unhitched: String,
    pub(super) hitch_radius_m: f32,
    pub(super) steer_mps: f32,
    pub(super) keys: u8,
    pub(super) pending_clips: [u64; MAX_STAGES],
    pub(super) pending_joints: [u64; MAX_STAGES],
    pub(super) pending_clip_n: usize,
    pub(super) biosphere_clock_s: f64,
    pub(super) dirty: bool,
}

impl Live {
    pub fn actions(&self) -> &[Action] {
        &self.actions
    }

    pub fn panel_label(&self) -> &str {
        &self.panel_label
    }

    pub fn hitch_radius_m(&self) -> f32 {
        self.hitch_radius_m
    }

    /// Q42/Vibe travel copy for the live hitch state. Player never hardcodes it.
    pub fn travel_status(&self) -> &str {
        let msg = if self.unhitch_ready() && !self.gate_ready() {
            self.travel_message_unhitched.as_str()
        } else {
            self.travel_message_hitched.as_str()
        };
        if msg.is_empty() {
            self.travel_message.as_str()
        } else {
            msg
        }
    }

    /// Planar XZ proximity of the gate group's parked freeze to a standing
    /// (travelsHitched, not travelsUnhitched) hitch-anchor parked freeze.
    pub fn hitch_near(&self) -> bool {
        parked_within_radius(self.gate_parked(), self.anchor_parked(), self.hitch_radius_m)
    }

    /// Drain walk-stage clip hashes for portal SKL1. Missing clips are ignored.
    pub fn take_pending_clips(&mut self, out: &mut [(u64, u64)]) -> usize {
        let n = self.pending_clip_n.min(out.len()).min(MAX_STAGES);
        for i in 0..n {
            out[i] = (self.pending_joints[i], self.pending_clips[i]);
        }
        self.pending_clip_n = 0;
        n
    }

    pub fn overlay(&self, asset_id: &str, has_placement: bool) -> [f64; 3] {
        let Some(g) = self.group_for(asset_id) else {
            return [0.; 3];
        };
        let pose = self.poses[g];
        let group = self.groups[g];
        let mut out = [0f64; 3];
        if !has_placement {
            for i in 0..3 {
                out[i] += group.origin[i] as f64;
            }
        }
        let travel = if self.group_travels(g) {
            self.travel_offset()
        } else {
            self.parked[g]
        };
        for i in 0..3 {
            out[i] += (group.delta[i] * pose) as f64;
            out[i] += travel[i] as f64;
        }
        out
    }

    /// Instance scale for the fold channel. Identity when the group does not fold.
    pub fn overlay_scale(&self, asset_id: &str) -> [f64; 3] {
        let Some(g) = self.group_for(asset_id) else {
            return [1.; 3];
        };
        let t = self.folds[g];
        let scale = self.groups[g].scale;
        [
            (1. + (scale[0] - 1.) * t) as f64,
            (1. + (scale[1] - 1.) * t) as f64,
            (1. + (scale[2] - 1.) * t) as f64,
        ]
    }

    pub fn receipt(&self) -> Value {
        json!({
            "engine": "QualiaDB holographic_scene + deontic",
            "schema": LOGIC_SCHEMA,
            "preset": self.preset,
            "family": self.family.name(),
            "groups": self.group_n,
            "stages": self.stage_n,
            "norms": self.norm_n,
            "gate": self.gate_ready(),
            "unhitched": self.unhitch_ready(),
            "hitchNear": self.hitch_near(),
            "hitchRadiusM": self.hitch_radius_m,
            "travel": self.pose_travel,
            "biosphereClockS": self.biosphere_clock_s,
            "party": self.party,
            "contract": self.contract
        })
    }

    /// Evaluate the generic fauna behavioral loop at `self.biosphere_clock_s`.
    #[cfg(target_arch = "wasm32")]
    #[allow(dead_code)]
    pub fn step_biosphere_fauna(
        &self,
        actors: &[FaunaLoopActor],
        reduced: bool,
    ) -> Vec<FaunaLoopStep> {
        step_fauna_behavioral_loop(actors, self.biosphere_clock_s, reduced)
    }

    /// Sample deterministic flora wind sway at `self.biosphere_clock_s`.
    #[cfg(target_arch = "wasm32")]
    #[allow(dead_code)]
    pub fn sample_flora_wind(
        &self,
        seed: u64,
        world_xz: [f32; 2],
        cfg: &FloraWindConfig,
        reduced: bool,
    ) -> [f64; 3] {
        flora_wind_sway_offset(self.biosphere_clock_s, seed, world_xz, cfg, reduced)
    }

    pub(super) fn gate_ready(&self) -> bool {
        self.gate_group == usize::MAX
            || (self.gate_group < self.group_n && self.poses[self.gate_group] >= 0.99)
    }

    pub(super) fn unhitch_ready(&self) -> bool {
        self.gate_group == usize::MAX
            || (self.gate_group < self.group_n && self.poses[self.gate_group] <= 0.01)
    }

    /// Travelling gate group, else the first group that currently travels.
    pub fn focus_group_index(&self) -> Option<usize> {
        if self.gate_group < self.group_n && self.group_travels(self.gate_group) {
            Some(self.gate_group)
        } else {
            (0..self.group_n).find(|&i| self.group_travels(i))
        }
    }

    /// Sequence-space position of the travelling party (origin + travel offset).
    pub fn focus_world(&self) -> [f32; 3] {
        let travel = match self.focus_group_index() {
            Some(i) if self.group_travels(i) => self.travel_offset(),
            Some(i) => self.parked[i],
            None => self.travel_offset(),
        };
        [
            self.origin[0] + travel[0],
            self.origin[1] + travel[1],
            self.origin[2] + travel[2],
        ]
    }

    pub fn group_for(&self, asset_id: &str) -> Option<usize> {
        let mut best = None;
        let mut best_len = 0usize;
        for i in 0..self.group_n {
            for prefix in self.prefixes[i].split(',') {
                let prefix = prefix.trim();
                if prefix.is_empty() || !asset_id.starts_with(prefix) {
                    continue;
                }
                if prefix.len() > best_len {
                    best_len = prefix.len();
                    best = Some(i);
                }
            }
        }
        best
    }

    pub fn group_id_for_asset(&self, asset_id: &str) -> Option<&str> {
        self.group_for(asset_id)
            .map(|i| self.group_ids[i].as_str())
    }

    pub fn group_label(&self, i: usize) -> &str {
        if i >= self.group_n {
            return "";
        }
        if self.group_labels[i].is_empty() {
            self.group_ids[i].as_str()
        } else {
            self.group_labels[i].as_str()
        }
    }

    pub fn group_label_for(&self, group_id: &str) -> Option<&str> {
        self.group_ids
            .iter()
            .take(self.group_n)
            .position(|id| id == group_id)
            .map(|i| self.group_label(i))
    }

    /// Permitted sequence actions authored about this group.
    pub fn permitted_actions_about(&self, group_id: &str) -> Vec<&Action> {
        self.actions
            .iter()
            .filter(|a| a.about.iter().any(|g| g == group_id) && self.permitted(q_hash(&a.uri)))
            .collect()
    }

    fn gate_parked(&self) -> Option<[f32; 3]> {
        (self.gate_group < self.group_n).then(|| self.parked[self.gate_group])
    }

    fn anchor_parked(&self) -> Option<[f32; 3]> {
        let i = self.resolve_hitch_anchor()?;
        Some(self.parked[i])
    }

    fn resolve_hitch_anchor(&self) -> Option<usize> {
        if self.hitch_anchor < self.group_n && self.hitch_anchor != self.gate_group {
            return Some(self.hitch_anchor);
        }
        (0..self.group_n).find(|&i| {
            i != self.gate_group
                && self.groups[i].travels_hitched
                && !self.groups[i].travels_unhitched
        })
    }

    pub(super) fn queue_clip(&mut self, joint: u64, clip: u64) {
        if clip == 0 || self.pending_clip_n >= MAX_STAGES {
            return;
        }
        self.pending_joints[self.pending_clip_n] = joint;
        self.pending_clips[self.pending_clip_n] = clip;
        self.pending_clip_n += 1;
    }

    pub(super) fn group_travels(&self, i: usize) -> bool {
        if i >= self.group_n {
            return false;
        }
        if self.gate_ready() {
            self.groups[i].travels_hitched
        } else {
            self.groups[i].travels_unhitched
        }
    }

    pub(super) fn travel_offset(&self) -> [f32; 3] {
        let mut out = [0.; 3];
        for i in 0..3 {
            let a = self.travel_from[i];
            let b = self.travel_to[i];
            out[i] = a + (b - a) * self.pose_travel;
        }
        out
    }

    pub(super) fn sync_parked(&mut self) {
        let offset = self.travel_offset();
        for i in 0..self.group_n {
            if self.group_travels(i) {
                self.parked[i] = offset;
            }
        }
    }

    pub(super) fn stage_settled(&self) -> bool {
        (0..self.group_n).all(|i| {
            (self.poses[i] - self.goals[i]).abs() < 0.0005
                && (self.folds[i] - self.fold_goals[i]).abs() < 0.0005
        })
    }
}
