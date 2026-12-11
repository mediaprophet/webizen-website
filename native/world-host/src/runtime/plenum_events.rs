//! Webizen Plenum (`webizen-plenum`) Cross-HMC Double-Buffered `WorldEventBus`,
//! `EONT` Affordance Discovery, `DeonticInterrupt` Sandbox & Story `.hmc` Director.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Guarantees deterministic, loop-proof, capability-sandboxed interactions across independently
//! authored `.hmc` containers without hardcoding species/prop pairings in the host binary.

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::plenum_actor::SocialTrustPrincipal;
use super::plenum_world::WorldPos64;

pub const MAX_EVENTS_PER_TICK: u32 = 4;
pub const MAX_CAUSAL_HOPS: u8 = 4;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeonticBreach {
    ProhibitionBreach { topic: String, reason: String },
    CausalHopLimitExceeded { hops: u8 },
    PerTickQuotaExceeded { emitter_id: String },
    CrossHmcWriteDenied { caller_id: String, target_id: String },
    OutOfBoundsMountDenied { emitter_id: String },
    ChildMountQuotaExceeded { emitter_id: String, max_children: usize },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldEventEnvelope {
    pub emitter_id: String,
    pub target_id: String,
    pub topic_iri: String,
    pub payload_json: String,
    pub causal_hops: u8,
    pub root_cause_id: u64,
    pub emitter_local_seq: u32,
}

/// Double-buffered, canonically sorted `WorldEventBus` preventing mid-tick re-entrancy
/// and infinite `HMC_A <-> HMC_B` event cascades.
#[derive(Clone, Debug, Default)]
pub struct WorldEventBus {
    outbox: Vec<WorldEventEnvelope>,
    per_emitter_tick_count: BTreeMap<String, u32>,
    dedup_keys: BTreeSet<(String, String, String)>,
    pub dropped_breaches: u64,
}

impl WorldEventBus {
    pub fn emit(
        &mut self,
        trust: SocialTrustPrincipal,
        mut env: WorldEventEnvelope,
    ) -> Result<(), DeonticBreach> {
        // 1. Deontic capability gate: UntrustedSandbox cannot spoof privileged player/civics/camera topics
        let is_privileged_topic = env.topic_iri.starts_with("player.")
            || env.topic_iri.starts_with("civics.")
            || env.topic_iri.starts_with("camera.");
        if is_privileged_topic && !trust.allows_player_or_civics_events() {
            self.dropped_breaches += 1;
            return Err(DeonticBreach::ProhibitionBreach {
                topic: env.topic_iri,
                reason: "UntrustedSandbox principal prohibited from emitting privileged topic".into(),
            });
        }

        // 2. Causal hop cycle-breaker
        if env.causal_hops >= MAX_CAUSAL_HOPS {
            self.dropped_breaches += 1;
            return Err(DeonticBreach::CausalHopLimitExceeded {
                hops: env.causal_hops,
            });
        }

        // 3. Per-emitter per-tick quota
        let count = self
            .per_emitter_tick_count
            .entry(env.emitter_id.clone())
            .or_insert(0);
        if *count >= MAX_EVENTS_PER_TICK {
            self.dropped_breaches += 1;
            return Err(DeonticBreach::PerTickQuotaExceeded {
                emitter_id: env.emitter_id,
            });
        }

        // 4. Deduplicate identical (emitter, target, topic) within the same tick
        let key = (
            env.emitter_id.clone(),
            env.target_id.clone(),
            env.topic_iri.clone(),
        );
        if !self.dedup_keys.insert(key) {
            return Ok(());
        }

        env.emitter_local_seq = *count;
        *count += 1;
        self.outbox.push(env);
        Ok(())
    }

    /// Swap ping-pong buffers between tick `T` and tick `T + 1`, returning deterministically
    /// sorted events ordered by `(target_id, emitter_id, topic_iri, emitter_local_seq)`.
    pub fn swap_and_drain_sorted(&mut self) -> Vec<WorldEventEnvelope> {
        let mut batch = std::mem::take(&mut self.outbox);
        self.per_emitter_tick_count.clear();
        self.dedup_keys.clear();
        batch.sort_by(|a, b| {
            a.target_id
                .cmp(&b.target_id)
                .then_with(|| a.emitter_id.cmp(&b.emitter_id))
                .then_with(|| a.topic_iri.cmp(&b.topic_iri))
                .then_with(|| a.emitter_local_seq.cmp(&b.emitter_local_seq))
        });
        batch
    }
}

/// Per-HMC scoped state store enforcing zero cross-write authority (`urn:hmc:<instance_id>:state`).
#[derive(Clone, Debug, Default)]
pub struct ScopedHmcStateStore {
    partitions: BTreeMap<String, BTreeMap<String, f64>>,
}

impl ScopedHmcStateStore {
    pub fn write_scalar(
        &mut self,
        caller_instance_id: &str,
        owner_instance_id: &str,
        field: &str,
        value: f64,
    ) -> Result<(), DeonticBreach> {
        if caller_instance_id != owner_instance_id {
            return Err(DeonticBreach::CrossHmcWriteDenied {
                caller_id: caller_instance_id.to_string(),
                target_id: owner_instance_id.to_string(),
            });
        }
        self.partitions
            .entry(owner_instance_id.to_string())
            .or_default()
            .insert(field.to_string(), value);
        Ok(())
    }

    pub fn read_scalar(&self, owner_instance_id: &str, field: &str) -> Option<f64> {
        self.partitions
            .get(owner_instance_id)
            .and_then(|m| m.get(field))
            .copied()
    }
}

/// Spatial index of `EONT` affordances enabling any `.hmc` to discover & interact with any other `.hmc`.
#[derive(Clone, Debug)]
pub struct AffordanceRecord {
    pub instance_id: String,
    pub pos: WorldPos64,
    pub affordances: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct EontAffordanceIndex {
    records: BTreeMap<String, AffordanceRecord>,
}

impl EontAffordanceIndex {
    pub fn upsert(&mut self, instance_id: impl Into<String>, pos: WorldPos64, affordances: Vec<String>) {
        let id = instance_id.into();
        self.records.insert(
            id.clone(),
            AffordanceRecord {
                instance_id: id,
                pos,
                affordances,
            },
        );
    }

    /// Deterministic spatial query matching `affordance_iri`, sorted by `(dist_mm, instance_id)`.
    pub fn query_nearby(
        &self,
        origin: WorldPos64,
        radius_m: f64,
        affordance_iri: &str,
    ) -> Vec<(String, f64)> {
        let mut hits: Vec<(String, f64)> = self
            .records
            .values()
            .filter(|r| r.affordances.iter().any(|a| a == affordance_iri))
            .filter_map(|r| {
                let d = origin.dist_xz(r.pos);
                if d <= radius_m {
                    Some((r.instance_id.clone(), d))
                } else {
                    None
                }
            })
            .collect();
        hits.sort_by(|a, b| {
            let da = (a.1 * 1000.0).round() as i64;
            let db = (b.1 * 1000.0).round() as i64;
            da.cmp(&db).then_with(|| a.0.cmp(&b.0))
        });
        hits
    }
}

/// Declarative Story `.hmc` beat executed by `StoryHmcDirector` (`story.q42` + `director.vibe`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StoryBeat {
    pub beat_id: String,
    pub required_topics: Vec<String>,
    pub emit_topic_on_complete: Option<String>,
    pub next_beat: Option<String>,
}

#[derive(Clone, Debug)]
pub struct StoryHmcDirector {
    pub story_id: String,
    pub trust: SocialTrustPrincipal,
    pub zone_min_xz: [f64; 2],
    pub zone_max_xz: [f64; 2],
    pub current_beat_id: String,
    pub observed_topics: BTreeSet<String>,
    pub completed_beats: Vec<String>,
    pub mounted_children: Vec<(String, WorldPos64)>,
    beats: BTreeMap<String, StoryBeat>,
}

impl StoryHmcDirector {
    pub fn new(
        story_id: impl Into<String>,
        trust: SocialTrustPrincipal,
        zone_min_xz: [f64; 2],
        zone_max_xz: [f64; 2],
        initial_beat: impl Into<String>,
        beats: Vec<StoryBeat>,
    ) -> Self {
        let mut map = BTreeMap::new();
        for b in beats {
            map.insert(b.beat_id.clone(), b);
        }
        Self {
            story_id: story_id.into(),
            trust,
            zone_min_xz,
            zone_max_xz,
            current_beat_id: initial_beat.into(),
            observed_topics: BTreeSet::new(),
            completed_beats: Vec::new(),
            mounted_children: Vec::new(),
            beats: map,
        }
    }

    /// Bounded, zone-scoped child `.hmc` mount (enforces trust quota & owning zone bounds).
    pub fn request_mount_child(
        &mut self,
        hmc_uri: impl Into<String>,
        pos: WorldPos64,
    ) -> Result<(), DeonticBreach> {
        if pos.x < self.zone_min_xz[0]
            || pos.x > self.zone_max_xz[0]
            || pos.z < self.zone_min_xz[1]
            || pos.z > self.zone_max_xz[1]
        {
            return Err(DeonticBreach::OutOfBoundsMountDenied {
                emitter_id: self.story_id.clone(),
            });
        }
        let cap = self.trust.max_child_mounts();
        if self.mounted_children.len() >= cap {
            return Err(DeonticBreach::ChildMountQuotaExceeded {
                emitter_id: self.story_id.clone(),
                max_children: cap,
            });
        }
        self.mounted_children.push((hmc_uri.into(), pos));
        Ok(())
    }

    /// Feed delivered EventBus envelopes into the story beat graph; advances deterministically.
    pub fn process_events(
        &mut self,
        events: &[WorldEventEnvelope],
        bus: &mut WorldEventBus,
    ) -> Option<String> {
        for ev in events {
            self.observed_topics.insert(ev.topic_iri.clone());
        }
        let beat = self.beats.get(&self.current_beat_id)?.clone();
        if beat
            .required_topics
            .iter()
            .all(|req| self.observed_topics.contains(req))
        {
            self.completed_beats.push(beat.beat_id.clone());
            if let Some(topic) = beat.emit_topic_on_complete {
                let _ = bus.emit(
                    self.trust,
                    WorldEventEnvelope {
                        emitter_id: self.story_id.clone(),
                        target_id: "*".into(),
                        topic_iri: topic,
                        payload_json: "{}".into(),
                        causal_hops: 1,
                        root_cause_id: 1,
                        emitter_local_seq: 0,
                    },
                );
            }
            if let Some(next) = beat.next_beat {
                self.current_beat_id = next.clone();
                return Some(next);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate4_cross_hmc_story_director_and_eont_affordance_orchestration() {
        let mut eont = EontAffordanceIndex::default();
        eont.upsert(
            "grass-themeda-01",
            WorldPos64::new(1502.0, 504.0, 455.0),
            vec!["ecopunk:EdiblePasture".into()],
        );
        eont.upsert(
            "shelter-camp-01",
            WorldPos64::new(1510.0, 504.0, 465.0),
            vec!["ecopunk:ShelterCover".into(), "webizen:SitSurface".into()],
        );
        let pastures = eont.query_nearby(
            WorldPos64::new(1500.0, 504.0, 454.0),
            15.0,
            "ecopunk:EdiblePasture",
        );
        assert_eq!(pastures.len(), 1);
        assert_eq!(pastures[0].0, "grass-themeda-01");

        let mut bus = WorldEventBus::default();
        let mut story = StoryHmcDirector::new(
            "story:cotter-dusk-survey",
            SocialTrustPrincipal::TrustedCircle,
            [1450.0, 400.0],
            [1560.0, 520.0],
            "beat-observe-mob",
            vec![
                StoryBeat {
                    beat_id: "beat-observe-mob".into(),
                    required_topics: vec!["ecopunk:fauna_observed".into()],
                    emit_topic_on_complete: Some("story:mob_survey_complete".into()),
                    next_beat: Some("beat-shelter-debrief".into()),
                },
                StoryBeat {
                    beat_id: "beat-shelter-debrief".into(),
                    required_topics: vec!["webizen:shelter_entered".into()],
                    emit_topic_on_complete: None,
                    next_beat: None,
                },
            ],
        );
        bus.emit(
            SocialTrustPrincipal::SubscribedCommons,
            WorldEventEnvelope {
                emitter_id: "roo-mob-1".into(),
                target_id: "story:cotter-dusk-survey".into(),
                topic_iri: "ecopunk:fauna_observed".into(),
                payload_json: "{\"count\":5}".into(),
                causal_hops: 0,
                root_cause_id: 42,
                emitter_local_seq: 0,
            },
        )
        .unwrap();
        let delivered = bus.swap_and_drain_sorted();
        let next = story.process_events(&delivered, &mut bus);
        assert_eq!(next.as_deref(), Some("beat-shelter-debrief"));
        assert_eq!(story.completed_beats, vec!["beat-observe-mob"]);
    }

    #[test]
    fn gate5_adversarial_hmc_blocked_by_deontic_sandbox_and_loop_breaker() {
        let mut bus = WorldEventBus::default();
        // 1. Untrusted .hmc attempts to spoof privileged player.* and civics.* topics -> ProhibitionBreach
        let spoof = bus.emit(
            SocialTrustPrincipal::UntrustedSandbox,
            WorldEventEnvelope {
                emitter_id: "evil-hmc".into(),
                target_id: "*".into(),
                topic_iri: "civics.proposal_submitted".into(),
                payload_json: "{}".into(),
                causal_hops: 0,
                root_cause_id: 99,
                emitter_local_seq: 0,
            },
        );
        assert!(matches!(spoof, Err(DeonticBreach::ProhibitionBreach { .. })));

        // 2. Infinite ping-pong cascade (causal_hops >= MAX_CAUSAL_HOPS) -> dropped deterministically
        let loop_ev = bus.emit(
            SocialTrustPrincipal::SubscribedCommons,
            WorldEventEnvelope {
                emitter_id: "hmc-a".into(),
                target_id: "hmc-b".into(),
                topic_iri: "acoustic.emitted".into(),
                payload_json: "{}".into(),
                causal_hops: MAX_CAUSAL_HOPS,
                root_cause_id: 7,
                emitter_local_seq: 0,
            },
        );
        assert!(matches!(loop_ev, Err(DeonticBreach::CausalHopLimitExceeded { .. })));

        // 3. Cross-HMC state mutation attempt -> CrossHmcWriteDenied
        let mut store = ScopedHmcStateStore::default();
        assert!(matches!(
            store.write_scalar("evil-hmc", "grass-themeda-01", "biomass", 0.0),
            Err(DeonticBreach::CrossHmcWriteDenied { .. })
        ));
        assert!(store.write_scalar("grass-themeda-01", "grass-themeda-01", "biomass", 0.85).is_ok());

        // 4. Out-of-bounds child mount attempt -> OutOfBoundsMountDenied
        let mut story = StoryHmcDirector::new(
            "untrusted-story",
            SocialTrustPrincipal::UntrustedSandbox,
            [0.0, 0.0],
            [100.0, 100.0],
            "b0",
            vec![],
        );
        assert!(matches!(
            story.request_mount_child("qualia://spam/bomb", WorldPos64::new(5000.0, 0.0, 5000.0)),
            Err(DeonticBreach::OutOfBoundsMountDenied { .. })
        ));
    }
}
