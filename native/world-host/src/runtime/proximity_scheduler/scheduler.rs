//! Visitor stillness scheduler, streaming horizon helpers, and activity-aware LOD adjustment.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::stream::selection::LodLevel;
#[cfg(target_arch = "wasm32")]
use super::policy::AMBIENT_VIBE_URL;
use super::policy::{evaluate_vibe_policy, ActivityPhase, ProximityPolicy};
use std::cell::RefCell;

#[derive(Clone, Debug)]
pub struct ProximityActivitySnapshot {
    pub phase: ActivityPhase,
    pub stillness_s: f64,
    pub wildlife_stillness_s: f64,
    pub speed_mps: f64,
    pub encounter_emergence: f64,
    pub should_prefetch_wildlife: bool,
    pub anchor_pos: [f64; 3],
    pub anchor_yaw: f32,
    pub policy: ProximityPolicy,
}

#[derive(Clone, Debug)]
pub(super) struct SchedulerState {
    policy: ProximityPolicy,
    policy_requested: bool,
    initialized: bool,
    last_pos: [f64; 3],
    last_yaw: f32,
    last_pitch: f32,
    stillness_s: f64,
    wildlife_stillness_s: f64,
    speed_mps: f64,
    phase: ActivityPhase,
    encounter_emergence: f64,
    anchor_locked: bool,
    anchor_pos: [f64; 3],
    anchor_yaw: f32,
}

impl Default for SchedulerState {
    fn default() -> Self {
        Self {
            policy: ProximityPolicy::default(),
            policy_requested: false,
            initialized: false,
            last_pos: [0.0; 3],
            last_yaw: 0.0,
            last_pitch: 0.0,
            stillness_s: 0.0,
            wildlife_stillness_s: 0.0,
            speed_mps: 0.0,
            phase: ActivityPhase::Moving,
            encounter_emergence: 0.0,
            anchor_locked: false,
            anchor_pos: [-14.0, 4.4, 24.0],
            anchor_yaw: 0.0,
        }
    }
}

thread_local! {
    static SCHEDULER: RefCell<SchedulerState> = RefCell::new(SchedulerState::default());
}

fn shortest_angle_delta(a: f32, b: f32) -> f32 {
    let mut d = (a - b) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    } else if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    d.abs()
}

impl SchedulerState {
    pub(super) fn step(
        &mut self,
        dt_s: f64,
        visitor_pos: [f64; 3],
        cam_yaw: f32,
        cam_pitch: f32,
        explicit_speed_mps: f64,
        vehicle_or_flight_active: bool,
    ) -> ProximityActivitySnapshot {
        let dt = dt_s.clamp(0.0, 3.0);
        if !self.initialized {
            self.initialized = true;
            self.last_pos = visitor_pos;
            self.last_yaw = cam_yaw;
            self.last_pitch = cam_pitch;
            self.anchor_pos = visitor_pos;
            self.anchor_yaw = cam_yaw;
        }

        let (measured_speed, ang_speed) = if dt > 1e-4 {
            let dx = visitor_pos[0] - self.last_pos[0];
            let dy = visitor_pos[1] - self.last_pos[1];
            let dz = visitor_pos[2] - self.last_pos[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let spd_dt = dt.max(0.016);
            // Clamp teleports (> 15 m in one frame) so place switches reset cleanly without NaN spikes
            let lin = if dist > 15.0 {
                self.encounter_emergence = 0.0;
                self.anchor_locked = false;
                self.stillness_s = 0.0;
                self.wildlife_stillness_s = 0.0;
                0.0
            } else {
                dist / spd_dt
            };
            let dyaw = shortest_angle_delta(cam_yaw, self.last_yaw) as f64;
            let dpitch = (cam_pitch - self.last_pitch).abs() as f64;
            (lin.max(explicit_speed_mps.abs()), (dyaw.hypot(dpitch)) / spd_dt)
        } else {
            (explicit_speed_mps.abs(), 0.0)
        };

        self.last_pos = visitor_pos;
        self.last_yaw = cam_yaw;
        self.last_pitch = cam_pitch;
        self.speed_mps = measured_speed;

        // 1. Streaming / LOD stillness: resets on translational motion OR brisk camera sweep
        if measured_speed > self.policy.motion_reset_speed_mps
            || ang_speed > self.policy.camera_pan_reset_rad_s
        {
            self.stillness_s = 0.0;
        } else {
            self.stillness_s = (self.stillness_s + dt).min(600.0);
        }

        self.phase = if self.stillness_s >= self.policy.idle_after_s {
            ActivityPhase::Idle
        } else if self.stillness_s >= self.policy.calm_after_s {
            ActivityPhase::Calm
        } else {
            ActivityPhase::Moving
        };

        // 2. Wildlife encounter stillness: ignores gentle camera panning so the visitor can look
        //    around and watch the kangaroos & magpie family without startling them!
        let startled = (vehicle_or_flight_active && measured_speed > 0.35)
            || measured_speed > self.policy.startle_speed_mps;
        if startled {
            self.wildlife_stillness_s = 0.0;
            let retreat_rate = 1.0 / self.policy.retreat_duration_s.max(0.4);
            self.encounter_emergence = (self.encounter_emergence - dt * retreat_rate).max(0.0);
            if self.encounter_emergence <= 0.001 {
                self.anchor_locked = false;
            }
        } else if measured_speed > self.policy.motion_reset_speed_mps {
            // Slow walk: pause further emergence and gently drift back if visitor walks away > 14 m
            let drift = (visitor_pos[0] - self.anchor_pos[0])
                .hypot(visitor_pos[2] - self.anchor_pos[2]);
            if drift > 14.0 {
                let retreat_rate = 1.0 / self.policy.retreat_duration_s.max(0.4);
                self.encounter_emergence = (self.encounter_emergence - dt * retreat_rate).max(0.0);
                if self.encounter_emergence <= 0.001 {
                    self.anchor_locked = false;
                    self.wildlife_stillness_s = 0.0;
                }
            }
        } else {
            self.wildlife_stillness_s = (self.wildlife_stillness_s + dt).min(600.0);
            if self.wildlife_stillness_s >= self.policy.emerge_wildlife_after_s {
                if !self.anchor_locked {
                    self.anchor_locked = true;
                    self.anchor_pos = visitor_pos;
                    self.anchor_yaw = cam_yaw;
                }
                let emerge_rate = 1.0 / self.policy.emerge_duration_s.max(0.5);
                self.encounter_emergence = (self.encounter_emergence + dt * emerge_rate).min(1.0);
            }
        }

        let should_prefetch_wildlife =
            self.wildlife_stillness_s >= self.policy.prefetch_wildlife_after_s
                || self.encounter_emergence > 0.001;

        ProximityActivitySnapshot {
            phase: self.phase,
            stillness_s: self.stillness_s,
            wildlife_stillness_s: self.wildlife_stillness_s,
            speed_mps: self.speed_mps,
            encounter_emergence: self.encounter_emergence,
            should_prefetch_wildlife,
            anchor_pos: self.anchor_pos,
            anchor_yaw: self.anchor_yaw,
            policy: self.policy.clone(),
        }
    }

    pub(super) fn snapshot(&self) -> ProximityActivitySnapshot {
        ProximityActivitySnapshot {
            phase: self.phase,
            stillness_s: self.stillness_s,
            wildlife_stillness_s: self.wildlife_stillness_s,
            speed_mps: self.speed_mps,
            encounter_emergence: self.encounter_emergence,
            should_prefetch_wildlife: self.wildlife_stillness_s
                >= self.policy.prefetch_wildlife_after_s
                || self.encounter_emergence > 0.001,
            anchor_pos: self.anchor_pos,
            anchor_yaw: self.anchor_yaw,
            policy: self.policy.clone(),
        }
    }
}

pub fn apply_loaded_vibe_policy(source: &str) {
    let parsed = evaluate_vibe_policy(source);
    SCHEDULER.with(|s| {
        s.borrow_mut().policy = parsed;
    });
}

#[cfg(target_arch = "wasm32")]
pub fn ensure_vibe_policy_streamed() {
    let should_fetch = SCHEDULER.with(|s| {
        let mut st = s.borrow_mut();
        if st.policy_requested {
            false
        } else {
            st.policy_requested = true;
            true
        }
    });
    if !should_fetch {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(raw) = super::super::bytes(AMBIENT_VIBE_URL, 128 * 1024).await {
            if let Ok(src) = String::from_utf8(raw) {
                apply_loaded_vibe_policy(&src);
            }
        }
    });
}

pub fn step_visitor_activity(
    dt_s: f64,
    visitor_pos: [f64; 3],
    cam_yaw: f32,
    cam_pitch: f32,
    explicit_speed_mps: f64,
    vehicle_or_flight_active: bool,
) -> ProximityActivitySnapshot {
    SCHEDULER.with(|s| {
        s.borrow_mut().step(
            dt_s,
            visitor_pos,
            cam_yaw,
            cam_pitch,
            explicit_speed_mps,
            vehicle_or_flight_active,
        )
    })
}

pub fn current_activity_snapshot() -> ProximityActivitySnapshot {
    SCHEDULER.with(|s| s.borrow().snapshot())
}

#[cfg(target_arch = "wasm32")]
pub fn publish_proximity_telemetry(snap: &ProximityActivitySnapshot) {
    let Some(win) = web_sys::window() else {
        return;
    };
    let payload = serde_json::json!({
        "phase": snap.phase.as_str(),
        "stillness_s": (snap.stillness_s * 100.0).round() * 0.01,
        "wildlife_stillness_s": (snap.wildlife_stillness_s * 100.0).round() * 0.01,
        "speed_mps": (snap.speed_mps * 100.0).round() * 0.01,
        "encounter_emergence": (snap.encounter_emergence * 1000.0).round() * 0.001,
        "species_horizon_m": species_horizon_m(&snap.policy, snap.phase),
        "hmc_horizon_m": hmc_kit_horizon_m(&snap.policy, snap.phase),
        "max_fetches_per_tick": max_fetches_per_tick(&snap.policy, snap.phase),
    })
    .to_string();
    if let Ok(js_val) = js_sys::JSON::parse(&payload) {
        let _ = js_sys::Reflect::set(
            &win,
            &wasm_bindgen::JsValue::from_str("__webizenProximityState"),
            &js_val,
        );
    }
}

pub fn species_horizon_m(policy: &ProximityPolicy, phase: ActivityPhase) -> f32 {
    match phase {
        ActivityPhase::Moving => policy.moving_horizon_m,
        ActivityPhase::Calm => policy.calm_horizon_m,
        ActivityPhase::Idle => policy.idle_horizon_m,
    }
}

pub fn hmc_kit_horizon_m(policy: &ProximityPolicy, phase: ActivityPhase) -> f64 {
    match phase {
        ActivityPhase::Moving => policy.moving_hmc_horizon_m,
        ActivityPhase::Calm => policy.calm_hmc_horizon_m,
        ActivityPhase::Idle => policy.idle_hmc_horizon_m,
    }
}

pub fn max_fetches_per_tick(policy: &ProximityPolicy, phase: ActivityPhase) -> usize {
    match phase {
        ActivityPhase::Moving => policy.moving_max_fetches_per_tick,
        ActivityPhase::Calm => policy.calm_max_fetches_per_tick,
        ActivityPhase::Idle => policy.idle_max_fetches_per_tick,
    }
}

pub fn optional_exhibit_cap(policy: &ProximityPolicy, phase: ActivityPhase) -> usize {
    match phase {
        ActivityPhase::Moving => policy.moving_optional_exhibit_cap,
        ActivityPhase::Calm => policy.calm_optional_exhibit_cap,
        ActivityPhase::Idle => policy.idle_optional_exhibit_cap,
    }
}

pub fn adjust_lod_for_activity(
    base_lod: LodLevel,
    dist_m: f32,
    phase: ActivityPhase,
    policy: &ProximityPolicy,
    tier_id: &str,
    rhizosphere_active: bool,
) -> LodLevel {
    let is_tier_a = matches!(
        tier_id.trim().to_ascii_lowercase().as_str(),
        "tier-a" | "tiera" | "tier_a" | "a"
    );
    if !is_tier_a || rhizosphere_active {
        return base_lod;
    }
    match phase {
        ActivityPhase::Moving => {
            if dist_m > 32.0 {
                LodLevel::Lod2
            } else if base_lod == LodLevel::Lod0 && dist_m > policy.moving_lod0_radius_m {
                LodLevel::Lod1
            } else {
                base_lod
            }
        }
        ActivityPhase::Calm => {
            if dist_m > 42.0 {
                LodLevel::Lod2
            } else if dist_m <= policy.calm_lod0_radius_m {
                LodLevel::Lod0
            } else if base_lod == LodLevel::Lod0 {
                LodLevel::Lod1
            } else {
                base_lod
            }
        }
        ActivityPhase::Idle => {
            if dist_m > 46.0 {
                LodLevel::Lod2
            } else if dist_m <= policy.idle_lod0_radius_m {
                LodLevel::Lod0
            } else if base_lod == LodLevel::Lod0 {
                LodLevel::Lod1
            } else {
                base_lod
            }
        }
    }
}
