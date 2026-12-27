// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Deontic permission checks, predicate trigger evaluation, and channel interpolation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::live::Live;
use super::types::{macro_terrain_height_at, MAX_GROUPS, MAX_NORMS, MAX_STAGES};
use qualia_core_db::modalities::holographic_scene::{
    evaluate_predicate_triggers_zero_heap, pack_preset_command_quin, AssetStateNode,
    PredicateTriggerRule, ScheduledPresetCommand,
};
use qualia_core_db::modalities::logic::{
    compile_norm_quin, evaluate_deontic_contract, DeonticStatus, DeonticVerdict, OP_FORBID,
    OP_PERMIT,
};
use qualia_core_db::modalities::manifold::ManifoldCoordinate10D;
use qualia_core_db::modalities::spatio_temporal::TemporalOp;
use qualia_core_db::q_hash;
use vibe::animation::{evaluate_preset, AnimationFamily};
#[cfg(target_arch = "wasm32")]
type TriggerErr = wasm_bindgen::JsValue;
#[cfg(not(target_arch = "wasm32"))]
type TriggerErr = String;

#[inline]
fn trigger_err(v: impl ToString) -> TriggerErr {
    #[cfg(target_arch = "wasm32")]
    {
        super::super::err(v)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        v.to_string()
    }
}

impl Live {
    pub fn fire(&mut self, action_id: &str, reduced: bool) -> Result<String, TriggerErr> {
        let found = self
            .actions
            .iter()
            .find(|a| a.id == action_id)
            .cloned()
            .ok_or_else(|| trigger_err("Unknown sequence action"))?;
        if !self.permitted(q_hash(&found.uri)) {
            return Err(trigger_err(&self.forbid_message));
        }
        let trigger = q_hash(&found.trigger);
        if self.trigger_hitch_pose(trigger) && !self.hitch_near() {
            return Err(trigger_err(&self.forbid_message));
        }
        self.sync_parked();
        self.play_trigger(trigger, reduced)?;
        Ok(found.message)
    }

    pub fn travel_to(&mut self, x: f32, z: f32, reduced: bool) -> Result<bool, TriggerErr> {
        if !self.permitted(self.travel_action) {
            return Ok(false);
        }
        self.sync_parked();
        let dy = (macro_terrain_height_at(x as f64, z as f64)
            - macro_terrain_height_at(self.origin[0] as f64, self.origin[2] as f64))
            as f32;
        let dy = if dy.is_finite() { dy } else { 0. };
        let dest = [x - self.origin[0], dy, z - self.origin[2]];
        for i in 0..3 {
            let a = self.travel_from[i];
            let b = self.travel_to[i];
            self.travel_from[i] = a + (b - a) * self.pose_travel;
        }
        self.travel_to = dest;
        self.pose_travel = if reduced { 1. } else { 0. };
        self.clock_travel = 0.;
        self.dirty = true;
        let mover = (0..self.group_n)
            .find(|&i| self.group_travels(i))
            .map(|i| self.groups[i].id_hash)
            .unwrap_or(self.seq_hash);
        let _ = pack_preset_command_quin(
            mover,
            q_hash("subpart:travel"),
            q_hash(&self.preset),
            TemporalOp::Meets,
            2200,
            80,
            255,
            self.seq_hash,
            1,
        );
        Ok(true)
    }

    pub fn tick(&mut self, dt_ms: f32, reduced: bool) -> bool {
        let mut changed = false;
        let dt_s = (dt_ms as f64 / 1000.).max(0.);
        if !reduced {
            self.biosphere_clock_s += dt_s;
        }
        for i in 0..self.group_n {
            if advance_channel(
                &mut self.poses[i],
                self.goals[i],
                &mut self.clocks[i],
                dt_s as f32,
                self.family,
                &self.preset,
                reduced,
            ) {
                changed = true;
            }
            if advance_channel(
                &mut self.folds[i],
                self.fold_goals[i],
                &mut self.fold_clocks[i],
                dt_s as f32,
                self.family,
                &self.preset,
                reduced,
            ) {
                changed = true;
            }
        }
        if self.pose_travel < 0.9995 {
            self.clock_travel += dt_s as f32;
            let sample = evaluate_preset(self.family, &self.preset, self.clock_travel as f64);
            self.pose_travel = if reduced || sample.settled {
                1.
            } else {
                sample.scalar.clamp(0., 1.) as f32
            };
            changed = true;
        } else {
            self.pose_travel = 1.;
        }
        self.sync_parked();
        if self.follow_event != 0 && self.stage_settled() {
            let next = self.follow_event;
            self.follow_event = 0;
            let _ = self.play_trigger(next, reduced);
            changed = true;
        }
        if changed {
            self.dirty = true;
        }
        let dirty = self.dirty;
        self.dirty = false;
        dirty
    }

    fn trigger_hitch_pose(&self, trigger: u64) -> bool {
        let mut seen = [0u64; MAX_STAGES];
        let mut n = 0usize;
        let mut cur = trigger;
        while cur != 0 && n < MAX_STAGES && !seen[..n].contains(&cur) {
            seen[n] = cur;
            n += 1;
            let mut next = 0u64;
            for i in 0..self.stage_n {
                if self.stages[i].trigger != cur {
                    continue;
                }
                if self.stages[i].group == self.gate_group && self.stages[i].goal >= 0.99 {
                    return true;
                }
                if self.stages[i].follow != 0 {
                    next = self.stages[i].follow;
                }
            }
            cur = next;
        }
        false
    }

    pub(super) fn permitted(&self, action: u64) -> bool {
        if self.norm_n == 0 {
            return true;
        }
        let gate = self.gate_ready();
        let unhitched = self.unhitch_ready();
        let mut quins = [compile_norm_quin(0, OP_PERMIT, 0, 0, 0, 0, false); MAX_NORMS];
        let mut n = 0usize;
        for i in 0..self.norm_n {
            if self.norms[i].gate_defeater && !gate {
                continue;
            }
            if self.norms[i].unhitch_defeater && !unhitched {
                continue;
            }
            if self.norms[i].near_defeater && !self.hitch_near() {
                continue;
            }
            quins[n] = self.norms[i].quin;
            n += 1;
        }
        let mut out = [DeonticVerdict::default(); MAX_NORMS];
        let count = evaluate_deontic_contract(&quins[..n], 0, &mut out).unwrap_or(0);
        let mut forbid = false;
        let mut permit = false;
        for v in out[..count].iter() {
            if v.status != DeonticStatus::Active {
                continue;
            }
            if v.norm.object != action {
                continue;
            }
            if v.opcode == OP_FORBID {
                forbid = true;
            }
            if v.opcode == OP_PERMIT {
                permit = true;
            }
        }
        if forbid {
            false
        } else {
            permit || action == self.travel_action
        }
    }

    pub(super) fn play_trigger(&mut self, trigger: u64, reduced: bool) -> Result<(), TriggerErr> {
        let mut assets = [AssetStateNode {
            entity_did: 0,
            class_hash: 0,
            topic_hash: 0,
            position: [0.; 3],
            manifold: ManifoldCoordinate10D::default(),
            active_preset_hash: 0,
            active_subpart_hash: 0,
            remaining_duration_ms: 0,
        }; MAX_GROUPS];
        for i in 0..self.group_n {
            assets[i] = AssetStateNode {
                entity_did: self.groups[i].id_hash,
                class_hash: self.groups[i].id_hash,
                topic_hash: self.topic,
                position: [i as f32 * 4., 0., 0.],
                manifold: ManifoldCoordinate10D::default(),
                active_preset_hash: q_hash(&self.preset),
                active_subpart_hash: 0,
                remaining_duration_ms: 0,
            };
        }
        let mut rules = [PredicateTriggerRule {
            trigger_event_hash: 0,
            target_class_hash: 0,
            target_topic_hash: 0,
            target_subpart_hash: 0,
            preset_hash: 0,
            follow_up_preset_hash: 0,
            temporal_op: TemporalOp::Meets,
            max_radius_m: 80.,
            propagation_speed_mps: 0.,
            duration_ms: 1600,
            blend_in_ms: 80,
            amplitude_u8: 255,
        }; MAX_STAGES];
        let mut rule_n = 0usize;
        for i in 0..self.stage_n {
            if self.stages[i].trigger != trigger {
                continue;
            }
            rules[rule_n] = PredicateTriggerRule {
                trigger_event_hash: trigger,
                target_class_hash: self.groups[self.stages[i].group].id_hash,
                target_topic_hash: self.topic,
                target_subpart_hash: self.groups[self.stages[i].group].id_hash,
                preset_hash: q_hash(&self.preset),
                follow_up_preset_hash: self.stages[i].follow,
                temporal_op: TemporalOp::Meets,
                max_radius_m: 80.,
                propagation_speed_mps: 0.,
                duration_ms: self.stages[i].duration_ms,
                blend_in_ms: 80,
                amplitude_u8: 255,
            };
            rule_n += 1;
        }
        if rule_n == 0 {
            return Ok(());
        }
        let mut commands = [ScheduledPresetCommand {
            entity_did: 0,
            subpart_hash: 0,
            preset_hash: 0,
            follow_up_preset_hash: 0,
            temporal_op: TemporalOp::Meets,
            delay_ms: 0,
            duration_ms: 0,
            blend_in_ms: 0,
            amplitude_u8: 0,
            command_quin: compile_norm_quin(0, OP_PERMIT, 0, 0, 0, 0, false),
        }; MAX_STAGES];
        let fired = evaluate_predicate_triggers_zero_heap(
            &assets[..self.group_n],
            &rules[..rule_n],
            &[],
            trigger,
            [0.; 3],
            self.seq_hash,
            1,
            &mut commands,
        )
        .map_err(|_| trigger_err("Logic sequence trigger buffer is full"))?;
        self.follow_event = 0;
        for cmd in commands[..fired].iter() {
            if let Some(g) = (0..self.group_n).find(|&i| self.groups[i].id_hash == cmd.entity_did) {
                let stage = self
                    .stages
                    .iter()
                    .take(self.stage_n)
                    .find(|s| s.trigger == trigger && s.group == g);
                let goal = stage.map(|s| s.goal).unwrap_or(1.);
                let hitch_pose = g == self.gate_group && goal >= 0.99;
                if hitch_pose && !self.hitch_near() {
                    continue;
                }
                if stage.map(|s| s.fold).unwrap_or(false) {
                    self.fold_goals[g] = goal;
                    self.fold_clocks[g] = 0.;
                    if reduced {
                        self.folds[g] = goal;
                    }
                } else {
                    self.goals[g] = goal;
                    self.clocks[g] = 0.;
                    if reduced {
                        self.poses[g] = goal;
                    }
                }
                if let Some(clip) = stage.map(|s| s.clip) {
                    self.queue_clip(self.groups[g].id_hash, clip);
                }
                if cmd.follow_up_preset_hash != 0 {
                    self.follow_event = cmd.follow_up_preset_hash;
                }
            }
        }
        self.dirty = true;
        Ok(())
    }
}

fn advance_channel(
    pose: &mut f32,
    goal: f32,
    clock: &mut f32,
    dt_s: f32,
    family: AnimationFamily,
    preset: &str,
    reduced: bool,
) -> bool {
    if (*pose - goal).abs() < 0.0005 {
        *pose = goal;
        return false;
    }
    *clock += dt_s;
    let sample = evaluate_preset(family, preset, *clock as f64);
    let t = if reduced || sample.settled {
        1.
    } else {
        sample.scalar.clamp(0., 1.) as f32
    };
    let start = if goal > 0.5 { 0. } else { 1. };
    *pose = start + (goal - start) * t;
    if sample.settled || reduced {
        *pose = goal;
    }
    true
}
