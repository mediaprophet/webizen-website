// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Webizen Plenum (`webizen-plenum`) Generic 3-Tier `.hmc` Actor Runtime.
//!
//! Decouples the host binary from individual species, vehicles, props, and stories:
//! - Tier 0 (Zero-VM Native SoA): declarative clip propulsion & `EthologyMobScheduler` `Q16.16`
//!   kinematic integration + `SKL2` GPU palette slot binding.
//! - Tier 1 (Pre-Compiled `"VBC1"` Bytecode SoA): compiles `.hmc` `actuation.vibe` once on mount,
//!   caches `Arc<Chunk>`, and executes pure state transitions with deterministic step metering.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use vibe::bytecode::{compile, decode_chunk, encode_chunk, Chunk, Vm, MAX_CODE};
use vibe::{Budget, Value as VibeValue};

pub const VBC1_STEPS_NEAR: u64 = 2_500;
pub const VBC1_STEPS_MID: u64 = 1_000;
pub const VBC1_STEPS_FAR: u64 = 400;

pub const TIER_NEAR_RADIUS_M: f64 = 25.0;
pub const TIER_MID_RADIUS_M: f64 = 100.0;
pub const TIER_FAR_RADIUS_M: f64 = 250.0;

/// Relativistic social trust principal derived from the user's local `.q42` social graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SocialTrustPrincipal {
    PersonalSanctuary = 0,
    TrustedCircle = 1,
    SubscribedCommons = 2,
    UntrustedSandbox = 3,
}

impl SocialTrustPrincipal {
    pub const fn allows_player_or_civics_events(self) -> bool {
        matches!(self, Self::PersonalSanctuary | Self::TrustedCircle)
    }

    pub const fn max_child_mounts(self) -> usize {
        match self {
            Self::PersonalSanctuary => 128,
            Self::TrustedCircle => 64,
            Self::SubscribedCommons => 32,
            Self::UntrustedSandbox => 16,
        }
    }
}

/// Supported `.hmc` runtime controller script ABIs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlenumScriptAbi {
    Vibe01ActuationScalar,
    Vibe02ActorSoa,
}

/// Per-clip declarative locomotion & root-motion sync specification (stored in `manifest.q42`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlenumClipSpec {
    pub name: String,
    pub duration_s: f64,
    pub looping: bool,
    pub propulsion_window: [f64; 2],
    pub stride_m: f64,
    pub max_bank_rad: f64,
}

/// Declarative runtime descriptor parsed from an `.hmc` container's `manifest.q42`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlenumActorManifest {
    pub asset_id: String,
    pub asset_class: String,
    pub bounding_sphere_m: f64,
    pub root_joint_name: String,
    pub default_clip: String,
    pub clips: Vec<PlenumClipSpec>,
    pub activity_schedule: String,
    pub avoidance_radius_m: f64,
    pub trust_principal: SocialTrustPrincipal,
    pub script_abi: Option<PlenumScriptAbi>,
}

/// Species-agnostic cull radius (metres) computed purely from physical bounding radius
/// and the active Plenum quality scalar (`0.15..=1.0`).
pub fn generic_cull_radius_m(bounding_sphere_m: f64, quality_q: f64) -> f64 {
    let q = quality_q.clamp(0.15, 1.0);
    let r = bounding_sphere_m.max(0.15);
    (r * 210.0 * (0.55 + 0.45 * q)).clamp(90.0, 600.0)
}

impl PlenumActorManifest {
    pub fn generic_cull_radius_m(&self, quality_q: f64) -> f64 {
        generic_cull_radius_m(self.bounding_sphere_m, quality_q)
    }

    pub fn clip(&self, name: &str) -> Option<&PlenumClipSpec> {
        self.clips.iter().find(|c| c.name == name)
    }
}

/// Generic root-motion / gait-sync step progress for any clip's declared `propulsion_window`.
pub fn clip_propulsion_step(active_t: f64, clip: &PlenumClipSpec) -> f64 {
    if !active_t.is_finite() || clip.duration_s <= 1e-6 {
        return 0.0;
    }
    let cycles = active_t / clip.duration_s;
    let idx = cycles.floor();
    let frac = cycles - idx;
    let u0 = clip.propulsion_window[0].clamp(0.0, 0.99);
    let u1 = clip.propulsion_window[1].clamp(u0 + 1e-4, 1.0);
    let u = ((frac - u0) / (u1 - u0)).clamp(0.0, 1.0);
    idx + u * u * (3.0 - 2.0 * u)
}

/// Pre-compiled `"VBC1"` program cached once per `.hmc` archetype (never re-parsed per frame).
#[derive(Clone, Debug)]
pub struct CompiledActorProgram {
    pub asset_id: String,
    pub abi: PlenumScriptAbi,
    pub chunk: Arc<Chunk>,
    pub on_spawn_fn: Option<u16>,
    pub on_tick_fn: Option<u16>,
    pub on_event_fn: Option<u16>,
}

/// Cache of compiled `"VBC1"` actor controllers keyed by `(asset_id, content_sha256)`.
#[derive(Default)]
pub struct CompiledActorProgramCache {
    entries: BTreeMap<String, Arc<CompiledActorProgram>>,
}

impl CompiledActorProgramCache {
    pub fn new() -> Self { Self::default() }

    pub fn compile_and_cache_source(
        &mut self,
        cache_key: impl Into<String>,
        asset_id: impl Into<String>,
        abi: PlenumScriptAbi,
        source: &str,
    ) -> Result<Arc<CompiledActorProgram>, String> {
        let key = cache_key.into();
        if let Some(existing) = self.entries.get(&key) {
            return Ok(existing.clone());
        }
        let program = vibe::load_program(source)
            .map_err(|d| format!("VibeScript parse/check failed: {}", d.message))?;
        let chunk = compile(&program).map_err(|e| format!("VBC1 bytecode compile failed: {e:?}"))?;
        if chunk.code.len() > MAX_CODE {
            return Err(format!("VBC1 code segment {} bytes exceeds MAX_CODE ({MAX_CODE})", chunk.code.len()));
        }
        let compiled = Arc::new(CompiledActorProgram {
            asset_id: asset_id.into(),
            abi,
            on_spawn_fn: chunk.find_function("on_spawn"),
            on_tick_fn: chunk.find_function("on_tick"),
            on_event_fn: chunk.find_function("on_event"),
            chunk: Arc::new(chunk),
        });
        self.entries.insert(key, compiled.clone());
        Ok(compiled)
    }

    pub fn load_and_cache_vbc1(
        &mut self,
        cache_key: impl Into<String>,
        asset_id: impl Into<String>,
        abi: PlenumScriptAbi,
        vbc_bytes: &[u8],
    ) -> Result<Arc<CompiledActorProgram>, String> {
        let key = cache_key.into();
        if let Some(existing) = self.entries.get(&key) {
            return Ok(existing.clone());
        }
        let chunk = decode_chunk(vbc_bytes).map_err(|e| format!("VBC1 decode failed: {e:?}"))?;
        let compiled = Arc::new(CompiledActorProgram {
            asset_id: asset_id.into(),
            abi,
            on_spawn_fn: chunk.find_function("on_spawn"),
            on_tick_fn: chunk.find_function("on_tick"),
            on_event_fn: chunk.find_function("on_event"),
            chunk: Arc::new(chunk),
        });
        self.entries.insert(key, compiled.clone());
        Ok(compiled)
    }

    pub fn encode_cached_vbc1(&self, cache_key: &str) -> Option<Vec<u8>> {
        self.entries.get(cache_key).map(|p| encode_chunk(&p.chunk))
    }

    pub fn get(&self, cache_key: &str) -> Option<Arc<CompiledActorProgram>> {
        self.entries.get(cache_key).cloned()
    }

    pub fn len(&self) -> usize { self.entries.len() }
}

/// Scalar actuation output extracted from Tier 1 `"VBC1"` `on_tick` (zero `serde_json` overhead).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActorTickOutput {
    pub spine_pitch_rad: f64,
    pub head_stabilize_rad: f64,
    pub tail_counterbalance_rad: f64,
    pub limb_stride_swing_rad: f64,
    pub gait_pentapedal_weight: f64,
    pub gait_saltatorial_weight: f64,
}

/// Contiguous Structure-of-Arrays (SoA) actor state bank linking Tier 0/1 actors with
/// `SKL2` GPU bone-palette slices and 60 Hz `EthologyMobScheduler` entities.
#[derive(Default)]
pub struct ActorStateBank {
    pub world_pos64: Vec<[f64; 3]>,
    pub yaw_rad: Vec<f64>,
    pub bank_rad: Vec<f64>,
    pub speed_mps: Vec<f64>,
    pub foraging_01: Vec<f64>,
    pub vocalizing_01: Vec<f64>,
    pub accum_dt_s: Vec<f64>,
    pub last_output: Vec<ActorTickOutput>,
    pub skl2_joint_offset: Vec<Option<u16>>,
    pub ethology_entity_id: Vec<u64>,
    pub active_posture_id: Vec<u16>,
}

impl ActorStateBank {
    pub fn push(&mut self, world_pos64: [f64; 3], yaw_rad: f64, speed_mps: f64) -> usize {
        let idx = self.world_pos64.len();
        self.world_pos64.push(world_pos64);
        self.yaw_rad.push(yaw_rad);
        self.bank_rad.push(0.0);
        self.speed_mps.push(speed_mps);
        self.foraging_01.push(0.0);
        self.vocalizing_01.push(0.0);
        self.accum_dt_s.push(0.0);
        self.last_output.push(ActorTickOutput::default());
        self.skl2_joint_offset.push(None);
        self.ethology_entity_id.push(0);
        self.active_posture_id.push(0);
        idx
    }

    pub fn bind_skl2_and_ethology(&mut self, idx: usize, joint_offset: Option<u16>, entity_id: u64) {
        if idx < self.world_pos64.len() {
            self.skl2_joint_offset[idx] = joint_offset;
            self.ethology_entity_id[idx] = entity_id;
        }
    }

    /// Synchronize a slot's kinematic velocity, heading, and posture from `EthologyMobScheduler` `Q16.16`.
    pub fn apply_ethology_kinematic_q16(&mut self, idx: usize, kin_q16: [i32; 4], posture_id: u16, dt_s: f64) {
        if idx >= self.world_pos64.len() || !dt_s.is_finite() || dt_s <= 0.0 {
            return;
        }
        const INV_Q16: f64 = 1.0 / 65_536.0;
        let vx = (kin_q16[0] as f64) * INV_Q16;
        let vz = (kin_q16[1] as f64) * INV_Q16;
        let speed = vx.hypot(vz);
        self.world_pos64[idx][0] += vx * dt_s;
        self.world_pos64[idx][2] += vz * dt_s;
        if speed > 0.04 {
            self.yaw_rad[idx] = vx.atan2(vz);
        }
        self.speed_mps[idx] = speed;
        self.active_posture_id[idx] = posture_id;
        self.foraging_01[idx] = if posture_id == 0 { 1.0 } else { 0.0 };
    }

    pub fn len(&self) -> usize { self.world_pos64.len() }
}

/// Determine deterministic `"VBC1"` instruction budget and tick period from observer distance.
pub fn tier_budget_for_distance_m(dist_m: f64) -> (u64, f64) {
    if dist_m <= TIER_NEAR_RADIUS_M {
        (VBC1_STEPS_NEAR, 1.0 / 60.0)
    } else if dist_m <= TIER_MID_RADIUS_M {
        (VBC1_STEPS_MID, 1.0 / 15.0)
    } else if dist_m <= TIER_FAR_RADIUS_M {
        (VBC1_STEPS_FAR, 1.0 / 2.0)
    } else {
        (0, f64::INFINITY)
    }
}

/// Reusable per-thread `"VBC1"` execution workspace avoiding per-actor host allocations
/// while supporting deterministic `.hmc` actuation capabilities (`civics.*`, `poiesis.*`,
/// `biosphere.*`, `flora.*`, `fauna.*`, `geomorphic.*`, `hydrology.*`, `cosmos.*`,
/// `spaceweather.*`, `mycology.*`, `humanoid.*`).
pub struct PlenumVmWorkspace {
    pub host: world_canvas_core::ActuationLocalHost,
    pub args_buf: Vec<VibeValue>,
}

impl Default for PlenumVmWorkspace {
    fn default() -> Self {
        Self {
            host: world_canvas_core::ActuationLocalHost::default(),
            args_buf: Vec::with_capacity(8),
        }
    }
}

/// Execute a single Tier 1 `"VBC1"` `on_tick` transition with deterministic step metering.
pub fn tick_vbc1_actor_pooled(
    workspace: &mut PlenumVmWorkspace,
    program: &CompiledActorProgram,
    bank: &mut ActorStateBank,
    idx: usize,
    dt_s: f64,
    time_s: f64,
    observer_dist_m: f64,
) -> Result<bool, String> {
    let (steps, min_period_s) = tier_budget_for_distance_m(observer_dist_m);
    if steps == 0 { return Ok(false); }
    bank.accum_dt_s[idx] += dt_s.max(0.0);
    if bank.accum_dt_s[idx] + 1e-9 < min_period_s { return Ok(false); }
    let coalesced_dt = bank.accum_dt_s[idx];
    bank.accum_dt_s[idx] = 0.0;
    let Some(fn_idx) = program.on_tick_fn else { return Ok(false); };

    workspace.args_buf.clear();
    match program.abi {
        PlenumScriptAbi::Vibe01ActuationScalar => {
            workspace.args_buf.extend([
                VibeValue::F64(bank.speed_mps[idx]),
                VibeValue::F64(time_s),
                VibeValue::F64(bank.foraging_01[idx]),
                VibeValue::F64(bank.vocalizing_01[idx]),
            ]);
        }
        PlenumScriptAbi::Vibe02ActorSoa => {
            workspace.args_buf.extend([
                VibeValue::F64(bank.speed_mps[idx]),
                VibeValue::F64(time_s),
                VibeValue::F64(coalesced_dt),
                VibeValue::F64(bank.foraging_01[idx]),
                VibeValue::F64(observer_dist_m),
            ]);
        }
    }
    let mut vm = Vm::new(&program.chunk, &mut workspace.host, Budget::from_steps(steps));
    let val = vm
        .call_function(fn_idx, &workspace.args_buf)
        .map_err(|e| format!("VBC1 on_tick failed for {}: {e:?}", program.asset_id))?;

    if let VibeValue::Record(fields) = val {
        let f = |k: &str| -> f64 {
            fields.get(k).and_then(|v| match v {
                VibeValue::F64(x) if x.is_finite() => Some(*x),
                VibeValue::I64(i) => Some(*i as f64),
                _ => None,
            }).unwrap_or(0.0)
        };
        bank.last_output[idx] = ActorTickOutput {
            spine_pitch_rad: f("spine_pitch_rad"),
            head_stabilize_rad: f("head_stabilize_rad"),
            tail_counterbalance_rad: f("tail_counterbalance_rad"),
            limb_stride_swing_rad: f("limb_stride_swing_rad"),
            gait_pentapedal_weight: f("gait_pentapedal_weight"),
            gait_saltatorial_weight: f("gait_saltatorial_weight"),
        };
    }
    Ok(true)
}

/// Convenience wrapper for single-actor tests; hot loops should use [`tick_vbc1_actor_pooled`].
pub fn tick_vbc1_actor(
    program: &CompiledActorProgram,
    bank: &mut ActorStateBank,
    idx: usize,
    dt_s: f64,
    time_s: f64,
    observer_dist_m: f64,
) -> Result<bool, String> {
    let mut workspace = PlenumVmWorkspace::default();
    tick_vbc1_actor_pooled(&mut workspace, program, bank, idx, dt_s, time_s, observer_dist_m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_clip_propulsion_matches_saltatorial_and_pentapedal_windows() {
        let hop = PlenumClipSpec {
            name: "active".into(), duration_s: 0.667, looping: true,
            propulsion_window: [0.36, 0.96], stride_m: 2.85, max_bank_rad: 0.22,
        };
        assert_eq!(clip_propulsion_step(0.10, &hop), 0.0);
        let mid = clip_propulsion_step(0.667 * 0.66, &hop);
        assert!((mid - 0.5).abs() < 1e-6, "expected 0.5, got {mid}");
        assert!((clip_propulsion_step(0.667 * 0.98, &hop) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn zero_rebuild_vbc1_caches_and_runs_unseen_species_deterministically() {
        let echidna_vibe = r#"
pure fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo { return lo; }
    if x > hi { return hi; }
    return x;
}
pure fn on_tick(speed_ms: f64, time_s: f64, dt_s: f64, foraging: f64, dist_m: f64) {
    let curl = if dist_m < 6.0 { 1.0 } else { 0.0 };
    let waddle = clamp(speed_ms / 0.8, 0.0, 1.0) * (1.0 - curl);
    return {
        spine_pitch_rad: curl * 1.15, head_stabilize_rad: 0.0,
        tail_counterbalance_rad: 0.0, limb_stride_swing_rad: waddle * 0.42,
        gait_pentapedal_weight: waddle, gait_saltatorial_weight: 0.0
    };
}
"#;
        let mut cache = CompiledActorProgramCache::new();
        let prog = cache.compile_and_cache_source(
            "echidna-sha256", "urn:plenum:taxon:tachyglossus-aculeatus",
            PlenumScriptAbi::Vibe02ActorSoa, echidna_vibe,
        ).expect("compile VBC1");
        let vbc_bytes = cache.encode_cached_vbc1("echidna-sha256").expect("encode VBC1");
        let decoded = cache.load_and_cache_vbc1(
            "echidna-vbc-roundtrip", "urn:plenum:taxon:tachyglossus-aculeatus",
            PlenumScriptAbi::Vibe02ActorSoa, &vbc_bytes,
        ).expect("decode VBC1");
        assert_eq!(decoded.on_tick_fn, prog.on_tick_fn);

        let mut bank = ActorStateBank::default();
        let idx = bank.push([1500.0, 550.0, 450.0], 0.0, 0.6);
        bank.bind_skl2_and_ethology(idx, Some(28), 0xA101);
        assert_eq!(bank.skl2_joint_offset[idx], Some(28));
        assert!(tick_vbc1_actor(&prog, &mut bank, idx, 1.0 / 60.0, 1.0, 12.0).unwrap());
        assert!(bank.last_output[idx].gait_pentapedal_weight > 0.7);
        assert!(tick_vbc1_actor(&prog, &mut bank, idx, 1.0 / 60.0, 1.02, 4.0).unwrap());
        assert!((bank.last_output[idx].spine_pitch_rad - 1.15).abs() < 1e-6);
        assert!(!tick_vbc1_actor(&prog, &mut bank, idx, 1.0 / 60.0, 2.0, 300.0).unwrap());

        bank.apply_ethology_kinematic_q16(idx, [65_536, 0, 0, 0], 3, 0.5);
        assert!((bank.world_pos64[idx][0] - 1500.5).abs() < 1e-6);
        assert_eq!(bank.active_posture_id[idx], 3);
    }
}
