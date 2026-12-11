//! Webizen Plenum (`webizen-plenum`) Generic 3-Tier `.hmc` Actor Runtime.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Decouples the host binary ("the browser") from individual species, vehicles, props, and
//! stories ("the `.hmc` webpages"):
//! - **Tier 0 (Zero-VM Native SoA):** Declarative clip propulsion & ecology stepping directly
//!   from `manifest.q42` (`PlenumActorManifest`) with zero VM overhead.
//! - **Tier 1 (Pre-Compiled `"VBC1"` Bytecode SoA):** Compiles `.hmc` `actuation.vibe` once on
//!   mount (or loads verified `.vbc`), caches `Arc<Chunk>`, and executes pure state transitions
//!   with deterministic `Budget::from_steps(...)` metering (no per-frame AST re-parsing, no
//!   wall-clock ms-gating mid-step).
//! - **Relativistic Social Trust:** Trust principals are resolved from the user's own `.q42`
//!   social graph and deontic agreements, never hardcoded to a central server.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use vibe::bytecode::{compile, decode_chunk, encode_chunk, Chunk, Vm, MAX_CODE};
use vibe::{Budget, LocalHost, Value as VibeValue};

/// Deterministic `"VBC1"` instruction budgets by distance tier (never wall-clock ms).
pub const VBC1_STEPS_NEAR: u64 = 2_500;
pub const VBC1_STEPS_MID: u64 = 1_000;
pub const VBC1_STEPS_FAR: u64 = 400;

/// Distance thresholds (metres) for tick-rate LOD coalescing (`60 Hz` / `15 Hz` / `2 Hz` / hibernate).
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
    /// Legacy `eco-intent` scalar signature: `on_tick(speed_ms, time_s, foraging_active, vocalizing)`
    Vibe01ActuationScalar,
    /// Plenum 0.2 SoA pure transition: `on_tick(speed_ms, time_s, dt_s, state_code, nearest_dist_m)`
    Vibe02ActorSoa,
}

/// Per-clip declarative locomotion & root-motion sync specification (stored in `manifest.q42`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlenumClipSpec {
    pub name: String,
    pub duration_s: f64,
    pub looping: bool,
    /// Normalized `[u0, u1]` cycle phase window during which forward ground translation occurs
    /// (e.g. `[0.36, 0.96]` for bipedal saltation, `[0.25, 0.68]` for pentapedal tripod-vault).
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
    /// Compute generic cull radius (metres) from physical `bounding_sphere_m` and a minimum
    /// screen-space solid-angle threshold—zero hardcoded species name checks.
    pub fn generic_cull_radius_m(&self, quality_q: f64) -> f64 {
        generic_cull_radius_m(self.bounding_sphere_m, quality_q)
    }

    pub fn clip(&self, name: &str) -> Option<&PlenumClipSpec> {
        self.clips.iter().find(|c| c.name == name)
    }
}

/// Generic root-motion / gait-sync step progress for *any* clip's declared `propulsion_window`.
/// Replaces species-specific `saltatorial_step` in `play.rs`.
pub fn clip_propulsion_step(active_t: f64, clip: &PlenumClipSpec) -> f64 {
    if !active_t.is_finite() || clip.duration_s <= 1e-6 {
        return 0.0;
    }
    let cycles = active_t / clip.duration_s;
    let idx = cycles.floor();
    let frac = cycles - idx;
    let u0 = clip.propulsion_window[0].clamp(0.0, 0.99);
    let u1 = clip.propulsion_window[1].clamp(u0 + 1e-4, 1.0);
    let span = u1 - u0;
    let u = ((frac - u0) / span).clamp(0.0, 1.0);
    let smooth = u * u * (3.0 - 2.0 * u);
    idx + smooth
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

/// LRU-ready cache of compiled `"VBC1"` actor controllers keyed by `(asset_id, content_sha256)`.
#[derive(Default)]
pub struct CompiledActorProgramCache {
    entries: BTreeMap<String, Arc<CompiledActorProgram>>,
}

impl CompiledActorProgramCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Compile a `.vibe` source controller once into `"VBC1"` bytecode and cache it.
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
        let chunk = compile(&program)
            .map_err(|e| format!("VBC1 bytecode compile failed: {e:?}"))?;
        if chunk.code.len() > MAX_CODE {
            return Err(format!(
                "VBC1 code segment {} bytes exceeds MAX_CODE ({MAX_CODE})",
                chunk.code.len()
            ));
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

    /// Decode and cache pre-compiled `"VBC1"` bytes from an `.hmc` `dist/*.vbc` entry.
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
        let chunk = decode_chunk(vbc_bytes)
            .map_err(|e| format!("VBC1 decode failed: {e:?}"))?;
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
        self.entries
            .get(cache_key)
            .map(|p| encode_chunk(&p.chunk))
    }

    pub fn get(&self, cache_key: &str) -> Option<Arc<CompiledActorProgram>> {
        self.entries.get(cache_key).cloned()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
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

/// Contiguous Structure-of-Arrays (SoA) actor state bank for Tier 0 & Tier 1 simulation.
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
        idx
    }

    pub fn len(&self) -> usize {
        self.world_pos64.len()
    }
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

/// Reusable per-thread `"VBC1"` execution workspace avoiding per-actor `LocalHost` & argument `Vec`
/// heap allocations across 60 Hz SoA actor stepping.
pub struct PlenumVmWorkspace {
    pub host: LocalHost,
    pub args_buf: Vec<VibeValue>,
}

impl Default for PlenumVmWorkspace {
    fn default() -> Self {
        Self {
            host: LocalHost::default(),
            args_buf: Vec::with_capacity(8),
        }
    }
}

/// Execute a single Tier 1 `"VBC1"` `on_tick` transition for actor `idx` with deterministic
/// `Budget::from_steps(steps)` metering and `TickPolicy::Coalesce` cadence, using a caller-owned
/// pooled [`PlenumVmWorkspace`].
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
    if steps == 0 {
        return Ok(false);
    }
    bank.accum_dt_s[idx] += dt_s.max(0.0);
    if bank.accum_dt_s[idx] + 1e-9 < min_period_s {
        return Ok(false);
    }
    let coalesced_dt = bank.accum_dt_s[idx];
    bank.accum_dt_s[idx] = 0.0;

    let Some(fn_idx) = program.on_tick_fn else {
        return Ok(false);
    };

    workspace.args_buf.clear();
    match program.abi {
        PlenumScriptAbi::Vibe01ActuationScalar => {
            workspace.args_buf.push(VibeValue::F64(bank.speed_mps[idx]));
            workspace.args_buf.push(VibeValue::F64(time_s));
            workspace.args_buf.push(VibeValue::F64(bank.foraging_01[idx]));
            workspace.args_buf.push(VibeValue::F64(bank.vocalizing_01[idx]));
        }
        PlenumScriptAbi::Vibe02ActorSoa => {
            workspace.args_buf.push(VibeValue::F64(bank.speed_mps[idx]));
            workspace.args_buf.push(VibeValue::F64(time_s));
            workspace.args_buf.push(VibeValue::F64(coalesced_dt));
            workspace.args_buf.push(VibeValue::F64(bank.foraging_01[idx]));
            workspace.args_buf.push(VibeValue::F64(observer_dist_m));
        }
    }

    let mut vm = Vm::new(&program.chunk, &mut workspace.host, Budget::from_steps(steps));
    let val = vm
        .call_function(fn_idx, &workspace.args_buf)
        .map_err(|e| format!("VBC1 on_tick failed for {}: {e:?}", program.asset_id))?;

    if let VibeValue::Record(fields) = val {
        let f = |k: &str| -> f64 {
            fields
                .get(k)
                .and_then(|v| match v {
                    VibeValue::F64(x) if x.is_finite() => Some(*x),
                    VibeValue::I64(i) => Some(*i as f64),
                    _ => None,
                })
                .unwrap_or(0.0)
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
    tick_vbc1_actor_pooled(
        &mut workspace,
        program,
        bank,
        idx,
        dt_s,
        time_s,
        observer_dist_m,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_clip_propulsion_matches_saltatorial_and_pentapedal_windows() {
        let hop = PlenumClipSpec {
            name: "active".into(),
            duration_s: 0.667,
            looping: true,
            propulsion_window: [0.36, 0.96],
            stride_m: 2.85,
            max_bank_rad: 0.22,
        };
        // During ground contact recoil (frac < 0.36), forward translation stays strictly 0.0
        assert_eq!(clip_propulsion_step(0.10, &hop), 0.0);
        // Mid-flight (frac = 0.66 -> u = 0.5), smoothstep = 0.5
        let mid = clip_propulsion_step(0.667 * 0.66, &hop);
        assert!((mid - 0.5).abs() < 1e-6, "expected 0.5, got {mid}");
        // End of cycle (frac >= 0.96), completed 1.0 stride
        assert!((clip_propulsion_step(0.667 * 0.98, &hop) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn zero_rebuild_vbc1_caches_and_runs_unseen_species_deterministically() {
        // Brand-new species (Short-beaked Echidna) authored purely as a .vibe controller — zero Rust species enum!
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
        spine_pitch_rad: curl * 1.15,
        head_stabilize_rad: 0.0,
        tail_counterbalance_rad: 0.0,
        limb_stride_swing_rad: waddle * 0.42,
        gait_pentapedal_weight: waddle,
        gait_saltatorial_weight: 0.0
    };
}
"#;
        let mut cache = CompiledActorProgramCache::new();
        let prog = cache
            .compile_and_cache_source(
                "echidna-sha256",
                "urn:plenum:taxon:tachyglossus-aculeatus",
                PlenumScriptAbi::Vibe02ActorSoa,
                echidna_vibe,
            )
            .expect("compile VBC1");

        // Round-trip binary .vbc encoding/decoding
        let vbc_bytes = cache.encode_cached_vbc1("echidna-sha256").expect("encode VBC1");
        let decoded = cache
            .load_and_cache_vbc1(
                "echidna-vbc-roundtrip",
                "urn:plenum:taxon:tachyglossus-aculeatus",
                PlenumScriptAbi::Vibe02ActorSoa,
                &vbc_bytes,
            )
            .expect("decode VBC1");
        assert_eq!(decoded.on_tick_fn, prog.on_tick_fn);

        let mut bank = ActorStateBank::default();
        let idx = bank.push([1500.0, 550.0, 450.0], 0.0, 0.6);

        // Far away (12 m): walks smoothly
        assert!(tick_vbc1_actor(&prog, &mut bank, idx, 1.0 / 60.0, 1.0, 12.0).unwrap());
        assert!(bank.last_output[idx].gait_pentapedal_weight > 0.7);
        assert_eq!(bank.last_output[idx].spine_pitch_rad, 0.0);

        // Close approach (4 m): curls defensively without any host code knowing about echidnas!
        assert!(tick_vbc1_actor(&prog, &mut bank, idx, 1.0 / 60.0, 1.02, 4.0).unwrap());
        assert!((bank.last_output[idx].spine_pitch_rad - 1.15).abs() < 1e-6);
        assert_eq!(bank.last_output[idx].gait_pentapedal_weight, 0.0);

        // Beyond 250 m: hibernated (0 steps, returns false)
        assert!(!tick_vbc1_actor(&prog, &mut bank, idx, 1.0 / 60.0, 2.0, 300.0).unwrap());
    }
}
