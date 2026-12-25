//! Q42 SuperBlock & VibeScript rig loader for `macros::Live`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::knowledge::QuinIndex;
use super::live::Live;
use super::types::{
    Action, Group, Norm, Stage, CAMP_SCHEMA, LOGIC_SCHEMA, MAX_ACTIONS, MAX_GROUPS, MAX_NORMS,
    MAX_STAGES, DEFAULT_HITCH_RADIUS_M, DEFAULT_STEER_MPS,
};
use qualia_core_db::modalities::logic::{compile_norm_quin, OP_FORBID, OP_PERMIT};
use qualia_core_db::q_hash;
use serde_json::{json, Value};
use vibe::animation::AnimationFamily;

impl Live {
    pub fn from_world(
        host: &mut qualia_core_db::vibe_host::PoetSnapshot,
        source: &str,
    ) -> Result<Self, String> {
        let index = QuinIndex::from_host(host)?;
        let seq = find_sequence(&index)?;
        let schema = index.text(&seq, "schema")?;
        if schema != LOGIC_SCHEMA && schema != CAMP_SCHEMA {
            return Err("Unsupported logic sequence schema".into());
        }
        let family_name = index
            .text(&seq, "presetFamily")
            .unwrap_or_else(|_| "physical_dynamics".into());
        let family = AnimationFamily::from_name(&family_name)
            .ok_or("Unknown Vibe animation family in the logic sequence")?;
        let preset = index
            .text(&seq, "preset")
            .unwrap_or_else(|_| "spring_settle".into());
        let origin = [
            index.number(&seq, "originX").unwrap_or(0.) as f32,
            index.number(&seq, "originY").unwrap_or(0.) as f32,
            index.number(&seq, "originZ").unwrap_or(0.) as f32,
        ];
        let rig_fn = index.text(&seq, "rigFunction").unwrap_or_default();
        let rig = eval_rig(host, source, &rig_fn)?;
        let panel_label = index
            .text(&seq, "label")
            .or_else(|_| index.text(&seq, "id"))
            .unwrap_or_else(|_| "Sequence".into());
        let forbid_message = index.text(&seq, "forbidMessage").unwrap_or_else(|_| {
            "That action is not permitted until the sequence gate is complete.".into()
        });
        let travel_message = index
            .text(&seq, "travelMessage")
            .unwrap_or_else(|_| "Travelling to this place.".into());
        let travel_message_hitched = index
            .text(&seq, "travelMessageHitched")
            .unwrap_or_else(|_| travel_message.clone());
        let travel_message_unhitched = index
            .text(&seq, "travelMessageUnhitched")
            .unwrap_or_else(|_| travel_message.clone());
        let travel_action = q_hash(
            &index
                .text(&seq, "travelAction")
                .unwrap_or_else(|_| "urn:webizen:sequence:travel".into()),
        );
        let hitch_radius_m = index
            .number(&seq, "hitchRadiusM")
            .ok()
            .map(|n| n as f32)
            .filter(|n| n.is_finite() && *n > 0.)
            .unwrap_or(DEFAULT_HITCH_RADIUS_M);
        let steer_mps = index
            .number(&seq, "steerSpeedMps")
            .ok()
            .map(|n| n as f32)
            .filter(|n| n.is_finite() && *n > 0.)
            .unwrap_or(DEFAULT_STEER_MPS);
        let mut live = Self {
            groups: [Group {
                id_hash: 0,
                delta: [0.; 3],
                origin: [0.; 3],
                scale: [1.; 3],
                travels_hitched: true,
                travels_unhitched: false,
            }; MAX_GROUPS],
            group_ids: std::array::from_fn(|_| String::new()),
            prefixes: std::array::from_fn(|_| String::new()),
            group_labels: std::array::from_fn(|_| String::new()),
            group_n: 0,
            stages: [Stage {
                trigger: 0,
                group: 0,
                follow: 0,
                duration_ms: 1,
                goal: 1.,
                clip: 0,
                fold: false,
            }; MAX_STAGES],
            stage_n: 0,
            norms: [Norm {
                quin: compile_norm_quin(0, OP_PERMIT, 0, 0, 0, 0, false),
                gate_defeater: false,
                unhitch_defeater: false,
                near_defeater: false,
            }; MAX_NORMS],
            norm_n: 0,
            actions: Vec::new(),
            poses: [0.; MAX_GROUPS],
            goals: [0.; MAX_GROUPS],
            clocks: [0.; MAX_GROUPS],
            folds: [0.; MAX_GROUPS],
            fold_goals: [0.; MAX_GROUPS],
            fold_clocks: [0.; MAX_GROUPS],
            travel_from: [0.; 3],
            travel_to: [0.; 3],
            parked: [[0.; 3]; MAX_GROUPS],
            pose_travel: 1.,
            clock_travel: 0.,
            origin,
            family,
            preset,
            party: 0,
            contract: 0,
            seq_hash: q_hash(&seq),
            topic: q_hash(&seq),
            travel_action,
            gate_group: usize::MAX,
            hitch_anchor: usize::MAX,
            follow_event: 0,
            panel_label,
            forbid_message,
            travel_message,
            travel_message_hitched,
            travel_message_unhitched,
            hitch_radius_m,
            steer_mps,
            keys: 0,
            pending_clips: [0; MAX_STAGES],
            pending_joints: [0; MAX_STAGES],
            pending_clip_n: 0,
            biosphere_clock_s: 0.0,
            dirty: true,
        };
        if let Some(o) = vec3(rig.get("origin")) {
            live.origin = o;
        }
        if let Some(r) = rig.get("hitch_radius_m").and_then(Value::as_f64) {
            if r.is_finite() && r > 0. {
                live.hitch_radius_m = r as f32;
            }
        }
        if let Some(s) = rig.get("steer_speed_mps").and_then(Value::as_f64) {
            if s.is_finite() && s > 0. {
                live.steer_mps = s as f32;
            }
        }
        live.load_groups(&index, &seq, &rig)?;
        live.load_actions(&index, &seq, &rig)?;
        live.load_stages(&index, &seq)?;
        live.load_norms(&index, &seq)?;
        let gate_id = index.text(&seq, "gateGroup").unwrap_or_default();
        if !gate_id.is_empty() {
            live.gate_group = live
                .group_ids
                .iter()
                .take(live.group_n)
                .position(|id| id == &gate_id)
                .ok_or_else(|| format!("Logic sequence names unknown gate group {gate_id}"))?;
        }
        let anchor_id = index.text(&seq, "hitchAnchorGroup").unwrap_or_default();
        if !anchor_id.is_empty() {
            live.hitch_anchor = live
                .group_ids
                .iter()
                .take(live.group_n)
                .position(|id| id == &anchor_id)
                .ok_or_else(|| {
                    format!("Logic sequence names unknown hitch anchor group {anchor_id}")
                })?;
        }
        Ok(live)
    }

    fn load_groups(&mut self, index: &QuinIndex, seq: &str, rig: &Value) -> Result<(), String> {
        let mut rows: Vec<(u64, String)> = Vec::new();
        for uri in index.rel(seq, "hasGroup") {
            rows.push((index.u64(&uri, "index").unwrap_or(0), uri));
        }
        rows.sort_by_key(|(n, _)| *n);
        for (_, uri) in rows {
            if self.group_n >= MAX_GROUPS {
                return Err("Logic sequence exceeds the host group budget".into());
            }
            let id = index.text(&uri, "id")?;
            let prefixes = index.text(&uri, "prefixes")?;
            let n = self.group_n;
            let travels = index.boolean(&uri, "travels").unwrap_or(true);
            self.groups[n] = Group {
                id_hash: q_hash(&uri),
                delta: [
                    index.number(&uri, "deltaX").unwrap_or(0.) as f32,
                    index.number(&uri, "deltaY").unwrap_or(0.) as f32,
                    index.number(&uri, "deltaZ").unwrap_or(0.) as f32,
                ],
                origin: [
                    index.number(&uri, "originX").unwrap_or(0.) as f32,
                    index.number(&uri, "originY").unwrap_or(0.) as f32,
                    index.number(&uri, "originZ").unwrap_or(0.) as f32,
                ],
                scale: [
                    index.number(&uri, "scaleX").unwrap_or(1.) as f32,
                    index.number(&uri, "scaleY").unwrap_or(1.) as f32,
                    index.number(&uri, "scaleZ").unwrap_or(1.) as f32,
                ],
                travels_hitched: index.boolean(&uri, "travelsHitched").unwrap_or(travels),
                travels_unhitched: index.boolean(&uri, "travelsUnhitched").unwrap_or(false),
            };
            if let Some(g) = rig_group(rig, &id) {
                if let Some(d) = vec3(g.get("delta")) {
                    self.groups[n].delta = d;
                }
                if let Some(o) = vec3(g.get("origin")) {
                    self.groups[n].origin = o;
                }
                if let Some(s) = vec3(g.get("scale")) {
                    self.groups[n].scale = s;
                }
                if let Some(h) = g.get("travels_hitched").and_then(Value::as_bool) {
                    self.groups[n].travels_hitched = h;
                } else if let Some(t) = g.get("travels").and_then(Value::as_bool) {
                    self.groups[n].travels_hitched = t;
                }
                if let Some(u) = g.get("travels_unhitched").and_then(Value::as_bool) {
                    self.groups[n].travels_unhitched = u;
                }
            }
            self.group_ids[n] = id;
            self.group_labels[n] = index
                .text(&uri, "label")
                .unwrap_or_else(|_| self.group_ids[n].clone());
            if let Some(l) = rig_group(rig, &self.group_ids[n])
                .and_then(|g| g.get("label"))
                .and_then(Value::as_str)
            {
                if !l.is_empty() {
                    self.group_labels[n] = l.to_string();
                }
            }
            self.prefixes[n] = match rig_group(rig, &self.group_ids[n])
                .and_then(|g| g.get("prefixes"))
                .and_then(Value::as_str)
            {
                Some(p) if !p.is_empty() => p.to_string(),
                _ => prefixes,
            };
            self.group_n += 1;
        }
        if self.group_n == 0 {
            return Err("Logic sequence has no groups".into());
        }
        Ok(())
    }

    fn load_actions(&mut self, index: &QuinIndex, seq: &str, rig: &Value) -> Result<(), String> {
        let mut rows: Vec<(u64, String)> = Vec::new();
        for uri in index.rel(seq, "hasAction") {
            rows.push((index.u64(&uri, "index").unwrap_or(0), uri));
        }
        rows.sort_by_key(|(n, _)| *n);
        for (_, uri) in rows {
            if self.actions.len() >= MAX_ACTIONS {
                break;
            }
            let id = index.text(&uri, "id")?;
            let mut label = index.text(&uri, "label")?;
            if let Some(a) = rig.get("actions").and_then(Value::as_array) {
                if let Some(found) = a.iter().find(|v| v["id"].as_str() == Some(id.as_str())) {
                    if let Some(l) = found["label"].as_str() {
                        label = l.to_string();
                    }
                }
            }
            let action_uri = index
                .text(&uri, "actionUri")
                .unwrap_or_else(|_| format!("urn:webizen:sequence:{id}"));
            let trigger = index
                .text(&uri, "triggerEvent")
                .unwrap_or_else(|_| format!("event:{id}"));
            let message = index
                .text(&uri, "statusMessage")
                .unwrap_or_else(|_| label.clone());
            let about: Vec<String> = index
                .rel(&uri, "aboutGroup")
                .iter()
                .filter_map(|iri| iri.rsplit('/').next())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .collect();
            self.actions.push(Action {
                id,
                label,
                uri: action_uri,
                trigger,
                message,
                about,
            });
        }
        Ok(())
    }

    fn load_stages(&mut self, index: &QuinIndex, seq: &str) -> Result<(), String> {
        let mut rows: Vec<(u64, String)> = Vec::new();
        for uri in index.rel(seq, "hasStage") {
            rows.push((index.u64(&uri, "index").unwrap_or(0), uri));
        }
        rows.sort_by_key(|(n, _)| *n);
        for (_, uri) in rows {
            if self.stage_n >= MAX_STAGES {
                return Err("Logic sequence exceeds the host stage budget".into());
            }
            let group_id = index.text(&uri, "targetGroup")?;
            let group = self
                .group_ids
                .iter()
                .take(self.group_n)
                .position(|id| id == &group_id)
                .ok_or_else(|| format!("Logic stage names unknown group {group_id}"))?;
            let follow = index.text(&uri, "followUpEvent").unwrap_or_default();
            let clip = index.text(&uri, "clipId").unwrap_or_default();
            let channel = index.text(&uri, "channel").unwrap_or_default();
            self.stages[self.stage_n] = Stage {
                trigger: q_hash(&index.text(&uri, "triggerEvent")?),
                group,
                follow: if follow.is_empty() { 0 } else { q_hash(&follow) },
                duration_ms: index.u64(&uri, "durationMs").unwrap_or(1600) as u16,
                goal: index.number(&uri, "goal").unwrap_or(1.) as f32,
                clip: if clip.is_empty() { 0 } else { q_hash(&clip) },
                fold: channel == "fold",
            };
            self.stage_n += 1;
        }
        Ok(())
    }

    fn load_norms(&mut self, index: &QuinIndex, seq: &str) -> Result<(), String> {
        for uri in index.rel(seq, "hasNorm") {
            if self.norm_n >= MAX_NORMS {
                return Err("Logic sequence exceeds the host norm budget".into());
            }
            let opcode = match index.text(&uri, "opcode")?.as_str() {
                "0x11" | "PERMIT" => OP_PERMIT,
                "0x12" | "FORBID" => OP_FORBID,
                _ => OP_PERMIT,
            };
            let action = q_hash(&index.text(&uri, "action")?);
            let party = q_hash(
                &index
                    .text(&uri, "party")
                    .unwrap_or_else(|_| "urn:webizen:sequence:party".into()),
            );
            let contract = q_hash(
                &index
                    .text(&uri, "contract")
                    .unwrap_or_else(|_| "urn:webizen:sequence:contract".into()),
            );
            self.party = party;
            self.contract = contract;
            let gated = index.boolean(&uri, "requiresGate").unwrap_or(false)
                || index.boolean(&uri, "requiresHitch").unwrap_or(false);
            let unhitched = index.boolean(&uri, "requiresUnhitch").unwrap_or(false);
            let near = index.boolean(&uri, "requiresHitchNear").unwrap_or(false)
                || index.boolean(&uri, "requiresProximity").unwrap_or(false);
            self.norms[self.norm_n] = Norm {
                quin: compile_norm_quin(
                    party,
                    opcode,
                    action,
                    action,
                    contract,
                    0,
                    gated || unhitched || near,
                ),
                gate_defeater: gated,
                unhitch_defeater: unhitched,
                near_defeater: near,
            };
            self.norm_n += 1;
        }
        Ok(())
    }
}

fn find_sequence(index: &QuinIndex) -> Result<String, String> {
    if let Ok(seq) = index.subject_of_schema(LOGIC_SCHEMA) {
        return Ok(seq);
    }
    index.subject_of_schema(CAMP_SCHEMA)
}

fn eval_rig(
    host: &mut qualia_core_db::vibe_host::PoetSnapshot,
    source: &str,
    name: &str,
) -> Result<Value, String> {
    if name.is_empty() {
        return Ok(json!({}));
    }
    crate::policy::evaluate(host, source, name, &[]).or_else(|_| Ok(json!({})))
}

fn rig_group<'a>(rig: &'a Value, id: &str) -> Option<&'a Value> {
    rig.get("groups")
        .and_then(Value::as_array)
        .and_then(|g| g.iter().find(|v| v["id"].as_str() == Some(id)))
}

fn vec3(v: Option<&Value>) -> Option<[f32; 3]> {
    let a = v?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some([
        a[0].as_f64()? as f32,
        a[1].as_f64()? as f32,
        a[2].as_f64()? as f32,
    ])
}
