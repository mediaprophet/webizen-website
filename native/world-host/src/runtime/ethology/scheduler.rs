// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! 60 Hz rational-clock fauna ethology scheduler backed by `qualia-p64-runtime::EthologyMobScheduler`,
//! `macropus_giganteus_ethology.n3` / `monaro_flora_rules.n3` cartridge constraints, and
//! `etalon-sim::navigation::OwnedNavMesh3D` funnel steering (`REQ-RIG-03`).

use etalon_sim::navigation::{NavMeshBuildConfig, NavMeshBuilder, OwnedNavMesh3D, Point3D};
use qualia_core_db::q_hash;
use qualia_p64_runtime::{
    q15_to_f16_bits, ActiveCue64, BiomechanicalLimits, EthologyMobScheduler, InstanceState64,
    CUE_MIN_INTERVAL_MS, FRAME_PERIOD_60HZ_BASE_US, MAX_CUE_VALID_HORIZON_MS,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::wind_cohorts::WindCohortTelemetry;

pub const HABITAT_TERRESTRIAL_DRY: u8 = 0;
pub const HABITAT_OBLIGATE_AQUATIC: u8 = 1;
pub const HABITAT_AVIAN_ARBOREAL: u8 = 2;

const Q16_SCALE: f64 = 65_536.0;
const INV_Q16: f64 = 1.0 / Q16_SCALE;
const MAX_SUBTICKS_PER_FRAME: usize = 8;

/// Declarative ethology cartridge limits parsed from `.n3` (`macropus_giganteus_ethology.n3`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EthologyCartridgeProfile {
    pub cartridge_id: String,
    pub karyotype: String,
    pub max_posture_id: u16,
    pub max_speed_q16: i32,
    pub max_turn_q16: i32,
    pub max_accel_q16: i32,
    pub alarm_call_uri: String,
    pub gust_alert_mm_s: u32,
}

impl Default for EthologyCartridgeProfile {
    fn default() -> Self {
        Self {
            cartridge_id: "macropus_giganteus_ethology.n3".into(),
            karyotype: "2n=16".into(),
            max_posture_id: 7,
            max_speed_q16: 131_072,
            max_turn_q16: 65_536,
            max_accel_q16: 32_768,
            alarm_call_uri: "q42://hmc/acoustics/macropus_alarm_thump.qac#profile".into(),
            gust_alert_mm_s: 9_500,
        }
    }
}

impl EthologyCartridgeProfile {
    pub fn biomechanical_limits(&self) -> BiomechanicalLimits {
        BiomechanicalLimits {
            max_posture_id: self.max_posture_id,
            max_speed_q16: self.max_speed_q16,
            max_turn_q16: self.max_turn_q16,
            max_accel_q16: self.max_accel_q16,
        }
    }
}

fn parse_n3_int(src: &str, predicate: &str) -> Option<i64> {
    for line in src.lines() {
        if let Some(pos) = line.find(predicate) {
            let tok = line[pos + predicate.len()..].split_whitespace().next()?;
            let clean = tok.trim_end_matches(|c: char| c == ';' || c == '.' || c == ',');
            if let Ok(v) = clean.parse::<i64>() { return Some(v); }
        }
    }
    None
}

/// Parse biomechanical bounds and alarm cascade parameters from a `macropus_giganteus_ethology.n3`
/// or `monaro_flora_rules.n3` cartridge document.
pub fn parse_ethology_cartridge_n3(n3_src: &str) -> EthologyCartridgeProfile {
    let mut p = EthologyCartridgeProfile::default();
    if let Some(v) = parse_n3_int(n3_src, "p64:maxPostureId") { p.max_posture_id = v.clamp(1, 32) as u16; }
    if let Some(v) = parse_n3_int(n3_src, "p64:maxSpeedQ16") { p.max_speed_q16 = v.clamp(16_384, 524_288) as i32; }
    if let Some(v) = parse_n3_int(n3_src, "p64:maxTurnQ16") { p.max_turn_q16 = v.clamp(8_192, 262_144) as i32; }
    if let Some(v) = parse_n3_int(n3_src, "p64:maxAccelQ16") { p.max_accel_q16 = v.clamp(8_192, 131_072) as i32; }
    if let Some(v) = parse_n3_int(n3_src, "math:greaterThan") {
        if v > 1_000 { p.gust_alert_mm_s = v as u32; }
    }
    p
}

/// Map canonical `MacropusPosture` (`0..=7`) to skeletal clip names.
pub const fn posture_to_clip(posture_id: u16) -> &'static str {
    match posture_id {
        0 | 5 | 6 => "rest",
        1 | 7 => "alert",
        2 => "walk",
        _ => "active",
    }
}

#[derive(Clone, Debug)]
pub struct EthologyActorRecord {
    pub entity_nquin_id: u64,
    pub scheduler_idx: usize,
    pub asset_id: String,
    pub placement_idx: usize,
    pub home_xz: [f64; 2],
    pub pos_xz: [f64; 2],
    pub yaw_rad: f64,
    pub patrol_radius_m: f64,
    pub habitat_kind: u8,
    pub waypoint_path: Vec<Point3D>,
    pub waypoint_cursor: usize,
    pub goal_seq: u32,
    pub last_cue_ms: Option<u64>,
    pub active_posture: u16,
    pub speed_mps: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EthologyTelemetrySnapshot {
    pub rational_60hz_ticks: u64,
    pub elapsed_us: u64,
    pub sim_clock_ms: u64,
    pub active_individuals: usize,
    pub cues_enqueued: u64,
    pub cues_drained: u64,
    pub navmesh_polygons: usize,
    pub navmesh_paths_solved: u64,
    pub active_cartridges: Vec<String>,
    pub posture_histogram: [u32; 8],
    pub alarm_cascades_triggered: u64,
    pub frozen_ellipse_fallback: bool,
    pub wind_cohorts: WindCohortTelemetry,
}

/// Live 60 Hz multi-individual fauna ethology coordinator backed by `EthologyMobScheduler`
/// and `etalon-sim`'s `OwnedNavMesh3D`.
pub struct LivingEthologyWorld {
    scheduler: EthologyMobScheduler<256, 64>,
    profile: EthologyCartridgeProfile,
    actors: Vec<EthologyActorRecord>,
    navmesh: Option<OwnedNavMesh3D>,
    accum_us: u64,
    cues_enqueued: u64,
    cues_drained: u64,
    navmesh_paths_solved: u64,
    alarm_cascades_triggered: u64,
}

impl LivingEthologyWorld {
    pub fn new(profile: EthologyCartridgeProfile) -> Self {
        let digest: [u8; 32] = Sha256::digest(profile.cartridge_id.as_bytes()).into();
        let scheduler = EthologyMobScheduler::<256, 64>::new(digest, profile.biomechanical_limits())
            .expect("valid EthologyMobScheduler limits");
        Self {
            scheduler, profile, actors: Vec::new(), navmesh: None, accum_us: 0,
            cues_enqueued: 0, cues_drained: 0, navmesh_paths_solved: 0, alarm_cascades_triggered: 0,
        }
    }

    pub fn new_cotter_default() -> Self {
        let mut w = Self::new(EthologyCartridgeProfile::default());
        w.build_navmesh_from_terrain_patch([-10.0, 20.0], 90.0, 12, |x, z| 3.5 + 0.015 * x + 0.01 * z);
        w
    }

    pub fn profile(&self) -> &EthologyCartridgeProfile { &self.profile }
    pub fn actors(&self) -> &[EthologyActorRecord] { &self.actors }
    pub fn navmesh_polygon_count(&self) -> usize {
        self.navmesh.as_ref().map_or(0, OwnedNavMesh3D::polygon_count)
    }

    /// Build a real walkable `OwnedNavMesh3D` patch from terrain elevation samples (`<= 42 deg` slopes).
    pub fn build_navmesh_from_terrain_patch<F: Fn(f64, f64) -> f64>(
        &mut self, center_xz: [f64; 2], half_span_m: f64, grid_n: usize, ground_fn: F,
    ) -> usize {
        let n = grid_n.clamp(4, 32);
        let step = (2.0 * half_span_m) / (n - 1) as f64;
        let mut positions = Vec::with_capacity(n * n);
        for iz in 0..n {
            let z = center_xz[1] - half_span_m + (iz as f64) * step;
            for ix in 0..n {
                let x = center_xz[0] - half_span_m + (ix as f64) * step;
                positions.push([x as f32, ground_fn(x, z) as f32, z as f32]);
            }
        }
        let mut tris = Vec::with_capacity((n - 1) * (n - 1) * 2);
        for iz in 0..(n - 1) {
            for ix in 0..(n - 1) {
                let (i00, i10) = ((iz * n + ix) as u32, (iz * n + ix + 1) as u32);
                let (i01, i11) = (((iz + 1) * n + ix) as u32, ((iz + 1) * n + ix + 1) as u32);
                tris.push([i00, i01, i10]);
                tris.push([i10, i01, i11]);
            }
        }
        let cfg = NavMeshBuildConfig { check_headroom: false, ..NavMeshBuildConfig::default() };
        match NavMeshBuilder::build_from_triangles(&positions, &tris, &cfg, None) {
            Ok(mesh) => { let count = mesh.polygon_count(); self.navmesh = Some(mesh); count }
            Err(_) => 0,
        }
    }

    /// Ensure an individual for `(asset_id, placement_idx)` is spawned in `EthologyMobScheduler`.
    pub fn ensure_actor(
        &mut self, asset_id: &str, placement_idx: usize, home_xz: [f64; 2],
        patrol_radius_m: f64, habitat_kind: u8, ground_y: f64,
    ) -> Result<usize, String> {
        if let Some(pos) = self.actors.iter().position(|a| a.asset_id == asset_id && a.placement_idx == placement_idx) {
            return Ok(pos);
        }
        let entity_nquin_id = q_hash(&format!("{asset_id}#{placement_idx}")).max(1);
        let mut digest = [0u8; 32];
        digest[..8].copy_from_slice(&entity_nquin_id.to_le_bytes());
        let state = InstanceState64 {
            entity_nquin_id, kinematic_regime: 2, active_lod_tier: 2, state_flags: habitat_kind,
            vigilance_arousal_f16: [q15_to_f16_bits(6_400), q15_to_f16_bits(4_800), 0, 0],
            physiological_state_f16: [q15_to_f16_bits(24_000), q15_to_f16_bits(22_000), 0, 0, 0, 0],
            recurrent_digest: digest,
        };
        let sched_idx = self.scheduler.spawn_individual(state)
            .map_err(|e| format!("spawn_individual({asset_id}#{placement_idx}): {e:?}"))?;
        let mut rec = EthologyActorRecord {
            entity_nquin_id, scheduler_idx: sched_idx, asset_id: asset_id.to_string(), placement_idx,
            home_xz, pos_xz: home_xz, yaw_rad: ((entity_nquin_id % 360) as f64).to_radians(),
            patrol_radius_m: patrol_radius_m.clamp(3.0, 28.0), habitat_kind,
            waypoint_path: Vec::new(), waypoint_cursor: 0, goal_seq: 0,
            last_cue_ms: None, active_posture: 2, speed_mps: 0.0,
        };
        self.plan_next_goal_for(&mut rec, ground_y);
        let out_idx = self.actors.len();
        self.actors.push(rec);
        Ok(out_idx)
    }

    fn plan_next_goal_for(&mut self, actor: &mut EthologyActorRecord, ground_y: f64) {
        actor.goal_seq = actor.goal_seq.wrapping_add(1);
        let h = actor.entity_nquin_id.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add((actor.goal_seq as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
        let angle = ((h & 0xFFFF) as f64 / 65_536.0) * std::f64::consts::TAU;
        let radius = actor.patrol_radius_m * (0.45 + 0.55 * (((h >> 16) & 0xFF) as f64 / 255.0));
        let start = [actor.pos_xz[0] as f32, ground_y as f32, actor.pos_xz[1] as f32];
        let goal = [(actor.home_xz[0] + angle.cos() * radius) as f32, ground_y as f32, (actor.home_xz[1] + angle.sin() * radius) as f32];
        let mut path = self.navmesh.as_ref().map(|nm| nm.find_path_3d(start, goal)).unwrap_or_default();
        if path.len() >= 2 { self.navmesh_paths_solved = self.navmesh_paths_solved.saturating_add(1); }
        else { path = vec![start, goal]; }
        actor.waypoint_path = path;
        actor.waypoint_cursor = 1.min(actor.waypoint_path.len().saturating_sub(1));
    }

    /// Advance the rational 60 Hz `EthologyMobScheduler`, issue rate-limited `ActiveCue64` cues
    /// along funnel-pulled `OwnedNavMesh3D` waypoints, and integrate individual world poses.
    pub fn step_frame<F: Fn(f64, f64) -> f64>(
        &mut self, dt_s: f64, visitor_xz: [f64; 2], _visitor_vel_xz: [f64; 2],
        gust_alert_active: bool, ground_fn: F,
    ) {
        let clamped_dt = if dt_s.is_finite() { dt_s.clamp(0.0, 0.12) } else { 0.0 };
        self.accum_us = self.accum_us.saturating_add((clamped_dt * 1_000_000.0).round() as u64);
        let mut ticks = 0usize;
        while self.accum_us >= FRAME_PERIOD_60HZ_BASE_US && ticks < MAX_SUBTICKS_PER_FRAME {
            let tick_us = self.scheduler.step_kinematics_60hz_tick();
            self.accum_us = self.accum_us.saturating_sub(tick_us);
            self.integrate_actors_tick((tick_us as f64) * 1.0e-6);
            ticks += 1;
        }
        if ticks == 0 && clamped_dt > 0.0 {
            let tick_us = self.scheduler.step_kinematics_60hz_tick();
            self.integrate_actors_tick((tick_us as f64) * 1.0e-6);
        }

        let now_ms = self.scheduler.sim_clock_ms().max(self.scheduler.last_global_clock_ms());
        let alarm_hash = q_hash(&self.profile.alarm_call_uri);
        let limits = self.scheduler.limits();

        for i in 0..self.actors.len() {
            let (pos_xz, sched_idx, entity_id, last_cue_ms, hab) = {
                let a = &self.actors[i];
                (a.pos_xz, a.scheduler_idx, a.entity_nquin_id, a.last_cue_ms, a.habitat_kind)
            };
            if let Some(&wp) = self.actors[i].waypoint_path.get(self.actors[i].waypoint_cursor) {
                if ((wp[0] as f64) - pos_xz[0]).hypot((wp[2] as f64) - pos_xz[1]) < 1.15 {
                    if self.actors[i].waypoint_cursor + 1 < self.actors[i].waypoint_path.len() {
                        self.actors[i].waypoint_cursor += 1;
                    } else {
                        let gy = ground_fn(pos_xz[0], pos_xz[1]);
                        let mut rec = self.actors[i].clone();
                        self.plan_next_goal_for(&mut rec, gy);
                        self.actors[i] = rec;
                    }
                }
            }
            if last_cue_ms.map_or(u64::MAX, |p| now_ms.saturating_sub(p)) < CUE_MIN_INTERVAL_MS as u64 {
                continue;
            }
            let (ax, az) = (pos_xz[0] - visitor_xz[0], pos_xz[1] - visitor_xz[1]);
            let vdist = ax.hypot(az);
            let yielding = vdist < 11.0 && hab != HABITAT_AVIAN_ARBOREAL;

            let (dx, dz, spd, posture, call_hash) = if yielding {
                let inv = 1.0 / vdist.max(0.05);
                self.alarm_cascades_triggered = self.alarm_cascades_triggered.saturating_add(1);
                (ax * inv, az * inv, 1.85, 4u16, alarm_hash)
            } else if gust_alert_active && hab == HABITAT_TERRESTRIAL_DRY {
                self.alarm_cascades_triggered = self.alarm_cascades_triggered.saturating_add(1);
                (0.0, 0.0, 0.15, 1u16, alarm_hash)
            } else if let Some(&wp) = self.actors[i].waypoint_path.get(self.actors[i].waypoint_cursor) {
                let (wx, wz) = ((wp[0] as f64) - pos_xz[0], (wp[2] as f64) - pos_xz[1]);
                let d = wx.hypot(wz).max(0.05);
                let s = match hab { HABITAT_OBLIGATE_AQUATIC => 1.05, HABITAT_AVIAN_ARBOREAL => 1.65, _ => 1.25 };
                (wx / d, wz / d, s, if d > 5.0 { 3u16 } else { 2u16 }, 0u64)
            } else {
                (0.0, 0.0, 0.0, 0u16, 0u64)
            };

            let cur_q16 = self.scheduler.current_kinematic_q16(sched_idx).unwrap_or([0; 4]);
            let horizon_ms: u32 = 4_000.min(MAX_CUE_VALID_HORIZON_MS);
            let max_dv = ((limits.max_accel_q16 as f64) * (horizon_ms as f64 / 1000.0) * 0.85).max(1.0);
            let (dvx, dvz) = (dx * spd * Q16_SCALE - cur_q16[0] as f64, dz * spd * Q16_SCALE - cur_q16[1] as f64);
            let scale = { let m = dvx.hypot(dvz); if m > max_dv { max_dv / m } else { 1.0 } };
            let target_vec = limits.clamp_vector([
                (cur_q16[0] as f64 + dvx * scale).round() as i32,
                (cur_q16[1] as f64 + dvz * scale).round() as i32,
                0, 0,
            ]);
            let cue = ActiveCue64 {
                source_entity_id: entity_id, valid_horizon_ms: horizon_ms,
                target_posture_id: posture.min(self.profile.max_posture_id),
                cue_flags: u16::from(gust_alert_active || yielding),
                acoustic_call_uri_hash: call_hash, locomotion_vector_q16: target_vec, reserved: [0u8; 24],
            };
            if self.scheduler.enqueue_async_cue(cue, now_ms).is_ok() {
                self.cues_enqueued = self.cues_enqueued.saturating_add(1);
                self.actors[i].last_cue_ms = Some(now_ms);
            }
        }
        while let Ok(Some(idx)) = self.scheduler.drain_next_cue_to_individual_at(now_ms) {
            self.cues_drained = self.cues_drained.saturating_add(1);
            if let Some(ind) = self.scheduler.individual(idx) {
                if let Some(a) = self.actors.iter_mut().find(|a| a.scheduler_idx == idx) {
                    a.active_posture = ind.kinematic_regime;
                }
            }
        }
    }

    fn integrate_actors_tick(&mut self, tick_dt_s: f64) {
        for actor in &mut self.actors {
            let kin = self.scheduler.current_kinematic_q16(actor.scheduler_idx).unwrap_or([0; 4]);
            let (vx, vz) = ((kin[0] as f64) * INV_Q16, (kin[1] as f64) * INV_Q16);
            let speed = vx.hypot(vz);
            actor.pos_xz[0] += vx * tick_dt_s;
            actor.pos_xz[1] += vz * tick_dt_s;
            actor.speed_mps = speed;
            if speed > 0.04 {
                let mut d = (vx.atan2(vz) - actor.yaw_rad + std::f64::consts::PI) % std::f64::consts::TAU;
                if d < 0.0 { d += std::f64::consts::TAU; }
                actor.yaw_rad += (d - std::f64::consts::PI) * (tick_dt_s * 6.0).min(1.0);
            }
            if let Some(ind) = self.scheduler.individual(actor.scheduler_idx) {
                actor.active_posture = ind.kinematic_regime;
            }
        }
    }

    pub fn telemetry_snapshot(&self, wind_cohorts: WindCohortTelemetry) -> EthologyTelemetrySnapshot {
        let mut posture_histogram = [0u32; 8];
        for a in &self.actors {
            posture_histogram[(a.active_posture as usize).min(7)] += 1;
        }
        EthologyTelemetrySnapshot {
            rational_60hz_ticks: self.scheduler.clock().tick_count(),
            elapsed_us: self.scheduler.clock().elapsed_us(),
            sim_clock_ms: self.scheduler.sim_clock_ms(),
            active_individuals: self.scheduler.active_count(),
            cues_enqueued: self.cues_enqueued,
            cues_drained: self.cues_drained,
            navmesh_polygons: self.navmesh_polygon_count(),
            navmesh_paths_solved: self.navmesh_paths_solved,
            active_cartridges: vec![self.profile.cartridge_id.clone(), "monaro_flora_rules.n3".into()],
            posture_histogram,
            alarm_cascades_triggered: self.alarm_cascades_triggered,
            frozen_ellipse_fallback: false,
            wind_cohorts,
        }
    }
}
