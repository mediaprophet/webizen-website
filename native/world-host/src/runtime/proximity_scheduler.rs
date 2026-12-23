//! Proximity and Visitor-Stillness Lazy-Loading Scheduler + Emergent Ambient Encounters.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Governs two coupled runtime behaviours without embedding assets in WASM:
//! 1. **Proximity & Stillness Lazy-Loading**: While the visitor is moving (walking, driving,
//!    flying, or rapidly sweeping the camera), streaming prioritizes immediate-proximity assets
//!    nearest-first with bounded per-tick HTTP fetches and compact LODs. As the visitor slows
//!    down (`Calm`) and rests (`Idle`), the streaming horizon and `Lod0` crispness radius expand
//!    progressively in the background.
//! 2. **Emergent Idle Wildlife Encounters**: When translational motion settles (`Idle`), nearby
//!    Eastern Grey Kangaroos (`Macropus giganteus`) and an Australian Magpie family
//!    (`Gymnorhina tibicen`) lazy-stream in and emerge from the bushline to graze, forage, and
//!    play in front of the visitor, retreating naturally into cover if startled by rapid motion.

#![allow(dead_code)]

use std::cell::RefCell;

use super::instances::Placement;
use super::stream::selection::LodLevel;

pub const AMBIENT_VIBE_URL: &str = "/world/ambient-encounters.vibe";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityPhase {
    Moving,
    Calm,
    Idle,
}

impl ActivityPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Moving => "moving",
            Self::Calm => "calm",
            Self::Idle => "idle",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProximityPolicy {
    pub moving_horizon_m: f32,
    pub calm_horizon_m: f32,
    pub idle_horizon_m: f32,

    pub moving_hmc_horizon_m: f64,
    pub calm_hmc_horizon_m: f64,
    pub idle_hmc_horizon_m: f64,

    pub moving_lod0_radius_m: f32,
    pub calm_lod0_radius_m: f32,
    pub idle_lod0_radius_m: f32,

    pub moving_max_fetches_per_tick: usize,
    pub calm_max_fetches_per_tick: usize,
    pub idle_max_fetches_per_tick: usize,

    pub moving_optional_exhibit_cap: usize,
    pub calm_optional_exhibit_cap: usize,
    pub idle_optional_exhibit_cap: usize,

    pub calm_after_s: f64,
    pub idle_after_s: f64,
    pub motion_reset_speed_mps: f64,
    pub camera_pan_reset_rad_s: f64,

    pub prefetch_wildlife_after_s: f64,
    pub emerge_wildlife_after_s: f64,
    pub emerge_duration_s: f64,
    pub retreat_duration_s: f64,
    pub startle_speed_mps: f64,

    pub magpie_slug: String,
    pub magpie_url: String,
    pub magpie_sha256: String,

    pub kangaroo_graze_slug: String,
    pub kangaroo_graze_url: String,
    pub kangaroo_graze_sha256: String,

    pub kangaroo_play_slug: String,
    pub kangaroo_play_url: String,
    pub kangaroo_play_sha256: String,
}

impl Default for ProximityPolicy {
    fn default() -> Self {
        Self {
            moving_horizon_m: 135.0,
            calm_horizon_m: 235.0,
            idle_horizon_m: 340.0,

            moving_hmc_horizon_m: 95.0,
            calm_hmc_horizon_m: 175.0,
            idle_hmc_horizon_m: 240.0,

            moving_lod0_radius_m: 0.0,
            calm_lod0_radius_m: 8.0,
            idle_lod0_radius_m: 11.5,

            moving_max_fetches_per_tick: 24,
            calm_max_fetches_per_tick: 32,
            idle_max_fetches_per_tick: 48,

            moving_optional_exhibit_cap: 24,
            calm_optional_exhibit_cap: 36,
            idle_optional_exhibit_cap: 64,

            calm_after_s: 2.0,
            idle_after_s: 4.2,
            motion_reset_speed_mps: 0.45,
            camera_pan_reset_rad_s: 0.65,

            prefetch_wildlife_after_s: 0.0,
            emerge_wildlife_after_s: 4.2,
            emerge_duration_s: 6.2,
            retreat_duration_s: 3.0,
            startle_speed_mps: 1.25,

            magpie_slug: String::new(),
            magpie_url: String::new(),
            magpie_sha256: String::new(),

            kangaroo_graze_slug: String::new(),
            kangaroo_graze_url: String::new(),
            kangaroo_graze_sha256: String::new(),

            kangaroo_play_slug: String::new(),
            kangaroo_play_url: String::new(),
            kangaroo_play_sha256: String::new(),
        }
    }
}

fn apply_policy_str_field(p: &mut ProximityPolicy, key: &str, str_val: &str) {
    match key {
        "magpie_slug" => p.magpie_slug = str_val.to_string(),
        "magpie_url" => p.magpie_url = str_val.to_string(),
        "magpie_sha256" => p.magpie_sha256 = str_val.to_string(),
        "kangaroo_graze_slug" => p.kangaroo_graze_slug = str_val.to_string(),
        "kangaroo_graze_url" => p.kangaroo_graze_url = str_val.to_string(),
        "kangaroo_graze_sha256" => p.kangaroo_graze_sha256 = str_val.to_string(),
        "kangaroo_play_slug" => p.kangaroo_play_slug = str_val.to_string(),
        "kangaroo_play_url" => p.kangaroo_play_url = str_val.to_string(),
        "kangaroo_play_sha256" => p.kangaroo_play_sha256 = str_val.to_string(),
        _ => {}
    }
}

fn apply_policy_num_field(p: &mut ProximityPolicy, key: &str, num: f64) {
    if !num.is_finite() {
        return;
    }
    match key {
        "moving_horizon_m" => p.moving_horizon_m = num.clamp(60.0, 500.0) as f32,
        "calm_horizon_m" => p.calm_horizon_m = num.clamp(80.0, 500.0) as f32,
        "idle_horizon_m" => p.idle_horizon_m = num.clamp(120.0, 600.0) as f32,
        "moving_hmc_horizon_m" => p.moving_hmc_horizon_m = num.clamp(50.0, 400.0),
        "calm_hmc_horizon_m" => p.calm_hmc_horizon_m = num.clamp(70.0, 400.0),
        "idle_hmc_horizon_m" => p.idle_hmc_horizon_m = num.clamp(100.0, 500.0),
        "moving_lod0_radius_m" => p.moving_lod0_radius_m = num.clamp(0.0, 80.0) as f32,
        "calm_lod0_radius_m" => p.calm_lod0_radius_m = num.clamp(5.0, 100.0) as f32,
        "idle_lod0_radius_m" => p.idle_lod0_radius_m = num.clamp(8.0, 120.0) as f32,
        "moving_max_fetches_per_tick" => {
            p.moving_max_fetches_per_tick = (num.round() as usize).clamp(1, 32)
        }
        "calm_max_fetches_per_tick" => {
            p.calm_max_fetches_per_tick = (num.round() as usize).clamp(1, 32)
        }
        "idle_max_fetches_per_tick" => {
            p.idle_max_fetches_per_tick = (num.round() as usize).clamp(1, 64)
        }
        "moving_optional_exhibit_cap" => {
            p.moving_optional_exhibit_cap = (num.round() as usize).clamp(0, 64)
        }
        "calm_optional_exhibit_cap" => {
            p.calm_optional_exhibit_cap = (num.round() as usize).clamp(1, 64)
        }
        "idle_optional_exhibit_cap" => {
            p.idle_optional_exhibit_cap = (num.round() as usize).clamp(1, 128)
        }
        "calm_after_s" => p.calm_after_s = num.clamp(0.4, 30.0),
        "idle_after_s" => p.idle_after_s = num.clamp(1.0, 60.0),
        "motion_reset_speed_mps" => p.motion_reset_speed_mps = num.clamp(0.05, 10.0),
        "camera_pan_reset_rad_s" => p.camera_pan_reset_rad_s = num.clamp(0.05, 10.0),
        "prefetch_wildlife_after_s" => p.prefetch_wildlife_after_s = num.clamp(0.0, 30.0),
        "emerge_wildlife_after_s" => p.emerge_wildlife_after_s = num.clamp(0.5, 60.0),
        "emerge_duration_s" => p.emerge_duration_s = num.clamp(0.5, 30.0),
        "retreat_duration_s" => p.retreat_duration_s = num.clamp(0.3, 20.0),
        "startle_speed_mps" => p.startle_speed_mps = num.clamp(0.2, 20.0),
        _ => {}
    }
}

/// Evaluate `/world/ambient-encounters.vibe` via `PoetSnapshot` (`crate::policy::evaluate`)
/// first when a function entrypoint (`ambient_policy`, `proximity_policy`,
/// `ambient_encounters_policy`, or `policy`) is exported, falling back to [`parse_vibe_policy`]
/// only when no function entrypoint is exported.
pub fn evaluate_vibe_policy(source: &str) -> ProximityPolicy {
    #[cfg(feature = "qualia-runtime")]
    if source.contains("fn ") {
        let mut host = qualia_core_db::vibe_host::PoetSnapshot::default();
        for entry_fn in [
            "ambient_policy",
            "proximity_policy",
            "ambient_encounters_policy",
            "policy",
        ] {
            if !source.contains(entry_fn) {
                continue;
            }
            if let Ok(serde_json::Value::Object(map)) =
                crate::policy::evaluate(&mut host, source, entry_fn, &[])
            {
                let mut p = parse_vibe_policy(source);
                for (k, v) in map {
                    if let Some(s) = v.as_str() {
                        apply_policy_str_field(&mut p, &k, s);
                    } else if let Some(n) = v.as_f64() {
                        apply_policy_num_field(&mut p, &k, n);
                    }
                }
                return p;
            }
        }
    }
    parse_vibe_policy(source)
}

pub fn parse_vibe_policy(source: &str) -> ProximityPolicy {
    let mut p = ProximityPolicy::default();
    for raw_line in source.lines() {
        let line = raw_line.split("//").next().unwrap_or("").trim();
        let Some(rest) = line.strip_prefix("let ") else {
            continue;
        };
        let Some((lhs, rhs_raw)) = rest.split_once('=') else {
            continue;
        };
        let key = lhs.split(':').next().unwrap_or(lhs).trim();
        let val = rhs_raw.trim().trim_end_matches(';').trim();
        if let Some(str_val) = val.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            apply_policy_str_field(&mut p, key, str_val);
            continue;
        }
        if let Ok(num) = val.parse::<f64>() {
            apply_policy_num_field(&mut p, key, num);
        }
    }
    p
}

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
struct SchedulerState {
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
    fn step(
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

    fn snapshot(&self) -> ProximityActivitySnapshot {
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
        if let Ok(raw) = super::bytes(AMBIENT_VIBE_URL, 128 * 1024).await {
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

// ---------------------------------------------------------------------------
// Lazy-Loading Horizon, Fetch-Pacing & Activity-Aware LOD Helpers
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Emergent Idle Wildlife Choreography (Kangaroos & Australian Magpie Family)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct AmbientEncounterUpdate {
    pub active: bool,
    pub magpie_placements: Vec<Placement>,
    pub magpie_clip: &'static str,
    pub roo_graze_placements: Vec<Placement>,
    pub roo_graze_clip: &'static str,
    pub roo_play_placements: Vec<Placement>,
    pub roo_play_clip: &'static str,
}

fn quat_from_yaw_pitch(yaw: f64, pitch: f64) -> [f64; 4] {
    let (hy, hp) = (yaw * 0.5, pitch * 0.5);
    let (sy, cy) = hy.sin_cos();
    let (sp, cp) = hp.sin_cos();
    [ cy * sp, sy * cp, -sy * sp, cy * cp ]
}

fn smoothstep01(t: f64) -> f64 {
    let u = t.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Find dry grassland near `(wx, wz)` so emergent wildlife never stands in creek water
/// (`y < 0.78 m`) or overlaps the parked vehicle/camperrig `(avoid_pos, avoid_r)`.
fn dry_ground_spot<F>(
    mut wx: f64,
    mut wz: f64,
    avoid_a: [f64; 2],
    avoid_b: [f64; 2],
    sample_ground: &F,
) -> (f64, f64, f64)
where
    F: Fn(f64, f64) -> f64,
{
    for &(ax, az, ar) in &[(avoid_a[0], avoid_a[1], 5.0), (avoid_b[0], avoid_b[1], 5.2)] {
        let dx = wx - ax;
        let dz = wz - az;
        let d = dx.hypot(dz);
        if d < ar {
            let push = if d > 1e-3 { (ar - d) / d } else { 1.0 };
            wx += if d > 1e-3 { dx * push } else { ar };
            wz += if d > 1e-3 { dz * push } else { 0.0 };
        }
    }
    let mut gy = sample_ground(wx, wz);
    if gy < 0.80 {
        // Search 8 compass directions upslope for dry grassland above creek level
        let mut best = (wx, wz, gy);
        for step_r in [4.5_f64, 9.0, 14.0] {
            for k in 0..8 {
                let ang = (k as f64) * std::f64::consts::FRAC_PI_4;
                let cx = wx + step_r * ang.cos();
                let cz = wz + step_r * ang.sin();
                let cy = sample_ground(cx, cz);
                if cy > best.2 {
                    best = (cx, cz, cy);
                }
            }
            if best.2 >= 0.85 {
                break;
            }
        }
        wx = best.0;
        wz = best.1;
        gy = best.2;
    }
    (wx, wz, gy)
}

pub fn compute_ambient_encounter_update<F>(
    snap: &ProximityActivitySnapshot,
    anim_s: f64,
    is_dusk: bool,
    avoid_car: [f64; 2],
    avoid_trailer: [f64; 2],
    sample_ground: F,
) -> AmbientEncounterUpdate
where
    F: Fn(f64, f64) -> f64,
{
    let e = smoothstep01(snap.encounter_emergence);
    if e <= 0.002 {
        let hidden_y = snap.anchor_pos[1] - 45.0;
        let stowed = |prefix: &str, count: usize| -> Vec<Placement> {
            (0..count)
                .map(|i| Placement {
                    id: format!("{prefix}-{i}"),
                    translation: [snap.anchor_pos[0], hidden_y, snap.anchor_pos[2]],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [0.001, 0.001, 0.001],
                })
                .collect()
        };
        return AmbientEncounterUpdate {
            active: false,
            magpie_placements: stowed("ambient-magpie", 4),
            magpie_clip: "rest",
            roo_graze_placements: stowed("ambient-roo-graze", 3),
            roo_graze_clip: "rest",
            roo_play_placements: stowed("ambient-roo-play", 2),
            roo_play_clip: "rest",
        };
    }

    // Forward & right basis vectors from the camera yaw where the visitor paused:
    // In Webizen's camera convention, look forward horizontal direction is `(-sin(yaw), -cos(yaw))`
    // or let's place wildlife in the forward clearing around anchor_pos using standard camera forward!
    let yaw = snap.anchor_yaw as f64;
    let fwd_x = -yaw.sin();
    let fwd_z = -yaw.cos();
    let right_x = fwd_z;
    let right_z = -fwd_x;

    let to_world = |right_m: f64, fwd_m: f64| -> (f64, f64) {
        (
            snap.anchor_pos[0] + right_x * right_m + fwd_x * fwd_m,
            snap.anchor_pos[2] + right_z * right_m + fwd_z * fwd_m,
        )
    };

    // Scale gently ramps from 0.25 at bushline edge (e=0) to full 1.0 by e=0.22 so emergence looks natural
    let vis_scale = (0.25 + 0.75 * (e / 0.22).clamp(0.0, 1.0)).clamp(0.25, 1.0);

    // 1. Australian Magpie Family (4 birds: 2 parents @ 1.0x + 2 playful juveniles @ 0.82x)
    //    Walk/flutter in from (+15 m right, +24 m fwd) to (+3.2 m right, +8.2 m fwd)
    let magpie_forage_burst = ((anim_s * 0.22).sin() > -0.25) || e < 0.92;
    let magpie_clip = if !is_dusk && magpie_forage_burst {
        "active"
    } else {
        "rest"
    };
    let magpie_base_r = 15.0 * (1.0 - e) + 3.2 * e;
    let magpie_base_f = 24.0 * (1.0 - e) + 8.2 * e;
    let mut magpie_placements = Vec::with_capacity(4);
    let magpie_specs = [
        // (role_scale, offset_r, offset_f, orbit_rx, orbit_rz, speed, phase)
        (1.02_f64, -0.9, 0.4, 1.35, 1.05, 0.52, 0.0),   // Adult male parent foraging
        (0.98_f64, 1.1, 0.9, 1.25, 0.95, -0.46, 1.7),   // Adult female parent foraging/carolling
        (0.82_f64, 0.2, -0.7, 1.75, 1.20, 0.95, 0.6),   // Juvenile #1 playful figure-eight chase
        (0.80_f64, 0.6, -0.4, 1.75, 1.20, 0.95, 0.15),  // Juvenile #2 playfully chasing #1!
    ];
    for (i, &(role_s, or_m, of_m, rx, rz, omega, ph)) in magpie_specs.iter().enumerate() {
        let t = anim_s * omega + ph;
        // Juveniles (i >= 2) weave a playful Lissajous figure-eight; parents walk calm foraging arcs
        let (local_dx, local_dz, vel_x, vel_z) = if i >= 2 {
            (
                rx * t.sin(),
                rz * (2.0 * t).sin() * 0.55,
                rx * omega * t.cos(),
                rz * 1.1 * omega * (2.0 * t).cos(),
            )
        } else {
            (
                rx * t.cos(),
                rz * t.sin(),
                -rx * omega * t.sin(),
                rz * omega * t.cos(),
            )
        };
        let (wx0, wz0) = to_world(magpie_base_r + or_m + local_dx, magpie_base_f + of_m + local_dz);
        let (wx, wz, gy) = dry_ground_spot(wx0, wz0, avoid_car, avoid_trailer, &sample_ground);
        let world_vx = right_x * vel_x + fwd_x * vel_z;
        let world_vz = right_z * vel_x + fwd_z * vel_z;
        let bird_yaw = world_vx.atan2(world_vz);
        // Playful tiny flutter hop for juveniles every ~3.4 s when fully emerged
        let hop_y = if i >= 2 && e > 0.75 {
            let h = ((anim_s * 1.85 + (i as f64) * 1.1).sin() - 0.72).max(0.0) * 0.85;
            h
        } else {
            0.0
        };
        let s = role_s * vis_scale;
        magpie_placements.push(Placement {
            id: format!("ambient-magpie-{i}"),
            translation: [wx, gy + hop_y, wz],
            rotation: quat_from_yaw_pitch(bird_yaw, 0.0),
            scale: [s, s, s],
        });
    }

    // 2. Grazing Eastern Grey Kangaroos (3 individuals: boomer 1.10x, doe 0.96x, yearling 0.85x)
    //    Emerge via slow 5-legged pentapedal walk ("walk", 1.333 s tripod-vault) from (-18 m, +30 m)
    //    to (-4.8 m, +13.5 m), then alternate calm stationary tripod grazing ("rest") with slow pentapedal steps!
    let emerge_dur = snap.policy.emerge_duration_s.max(0.5);
    let raw_e = snap.encounter_emergence.clamp(0.0, 1.0);
    let settle = ((e - 0.99) / 0.01).clamp(0.0, 1.0);

    let graze_walk_frac = ((anim_s + 2.0) % 16.0) / 16.0;
    let graze_walking = e < 0.96 || graze_walk_frac < 0.34;
    let roo_graze_clip = if graze_walking { "walk" } else { "rest" };
    // Sync pentapedal forward step to the Ca3-Ca13 tripod-vault window (Frames 11-28 = frac 0.25..0.68)
    let walk_active_t = if graze_walking {
        ((anim_s + 2.0) / 16.0).floor() * (16.0 * 0.34) + (graze_walk_frac * 16.0).min(16.0 * 0.34)
    } else {
        ((anim_s + 2.0) / 16.0).floor() * (16.0 * 0.34) + (16.0 * 0.34)
    };
    let walk_cycles = walk_active_t / 1.333;
    let walk_idx = walk_cycles.floor();
    let walk_u = (((walk_cycles - walk_idx) - 0.25) / 0.43).clamp(0.0, 1.0);
    let walk_prog = walk_idx + smoothstep01(walk_u);
    // Step-lock emergence to the pentapedal tripod-vault window so grazing kangaroos stay planted during stance
    let walk_delta_s = (walk_prog - walk_cycles) * 1.333;
    let e_walk_stepped = smoothstep01((raw_e * emerge_dur + walk_delta_s) / emerge_dur);
    let e_walk = e_walk_stepped * (1.0 - settle) + e * settle;
    let roo_graze_base_r = -18.0 * (1.0 - e_walk) - 4.8 * e_walk;
    let roo_graze_base_f = 30.0 * (1.0 - e_walk) + 13.5 * e_walk;

    let mut roo_graze_placements = Vec::with_capacity(3);
    let graze_specs = [
        (1.10_f64, -1.8, 1.4, 0.9, 0.22, 0.0),  // Adult male boomer
        (0.96_f64, 0.9, -0.4, 0.8, -0.20, 2.1), // Adult female doe
        (0.84_f64, -0.3, 2.6, 0.7, 0.25, 4.0),  // Grazing yearling
    ];
    for (i, &(role_s, or_m, of_m, wander_r, omega, ph)) in graze_specs.iter().enumerate() {
        let t = walk_prog * omega + ph;
        let lx = wander_r * t.cos();
        let lz = wander_r * 0.7 * t.sin();
        let (wx0, wz0) = to_world(roo_graze_base_r + or_m + lx, roo_graze_base_f + of_m + lz);
        let (wx, wz, gy) = dry_ground_spot(wx0, wz0, avoid_car, avoid_trailer, &sample_ground);
        let vx = -wander_r * omega * t.sin();
        let vz = wander_r * 0.7 * omega * t.cos();
        let wvx = right_x * vx + fwd_x * vz;
        let wvz = right_z * vx + fwd_z * vz;
        let ryaw = wvx.atan2(wvz);
        let s = role_s * vis_scale;
        roo_graze_placements.push(Placement {
            id: format!("ambient-roo-graze-{i}"),
            translation: [wx, gy, wz],
            rotation: quat_from_yaw_pitch(ryaw, 0.0),
            scale: [s, s, s],
        });
    }

    // 3. Playful Young Kangaroos (2 joeys/sub-adults @ 0.80x & 0.73x)
    //    Bound in and alternate playful chasing loops ("active") with nose-to-nose pauses ("rest")!
    let play_cycle_frac = ((anim_s + 1.5) % 14.0) / 14.0;
    let play_hopping = e < 0.95 || play_cycle_frac < 0.58;
    let roo_play_clip = if play_hopping { "active" } else { "rest" };
    // Smooth saltatorial step synced to 20-frame @ 30 fps (0.667 s) hop clip (Takeoff 0.36 -> Landing 0.96)
    let active_time = if play_hopping {
        ((anim_s + 1.5) / 14.0).floor() * (14.0 * 0.58) + (play_cycle_frac * 14.0).min(14.0 * 0.58)
    } else {
        ((anim_s + 1.5) / 14.0).floor() * (14.0 * 0.58) + (14.0 * 0.58)
    };
    let hop_cycles = active_time / 0.667;
    let hop_idx = hop_cycles.floor();
    let hop_u = (((hop_cycles - hop_idx) - 0.36) / 0.60).clamp(0.0, 1.0);
    let step_prog = hop_idx + smoothstep01(hop_u);
    // Step-lock emergence to the airborne saltatorial hop window so bounding kangaroos stay planted during stance
    let hop_delta_s = (step_prog - hop_cycles) * 0.667;
    let e_hop_stepped = smoothstep01((raw_e * emerge_dur + hop_delta_s) / emerge_dur);
    let e_hop = e_hop_stepped * (1.0 - settle) + e * settle;
    let roo_play_base_r = -18.0 * (1.0 - e_hop) - 4.8 * e_hop;
    let roo_play_base_f = 30.0 * (1.0 - e_hop) + 13.5 * e_hop;

    let hopping_airborne = play_hopping && hop_u > 0.0 && hop_u < 1.0;
    let hop_y = if hopping_airborne {
        0.65 * (std::f64::consts::PI * hop_u).sin()
    } else {
        0.0
    };
    let hop_pitch = if hopping_airborne {
        0.16 * (std::f64::consts::PI * hop_u).cos()
    } else {
        0.0
    };

    let mut roo_play_placements = Vec::with_capacity(2);
    for i in 0..2 {
        let role_s = if i == 0 { 0.80 } else { 0.73 };
        let lag = if i == 0 { 0.0 } else { -0.42 };
        let theta = step_prog * 0.34 + lag;
        let rx = 3.2;
        let rz = 2.3;
        let (wx0, wz0) = to_world(
            roo_play_base_r + 2.4 + rx * theta.cos(),
            roo_play_base_f - 1.4 + rz * theta.sin(),
        );
        let (wx, wz, gy) = dry_ground_spot(wx0, wz0, avoid_car, avoid_trailer, &sample_ground);
        let ryaw = if play_hopping {
            let lv_x = -rx * theta.sin();
            let lv_z = rz * theta.cos();
            let wvx = right_x * lv_x + fwd_x * lv_z;
            let wvz = right_z * lv_x + fwd_z * lv_z;
            wvx.atan2(wvz)
        } else {
            // During rest pauses, face each other nose-to-nose playfully!
            let base_ang = (right_x).atan2(right_z);
            if i == 0 {
                base_ang
            } else {
                base_ang + std::f64::consts::PI
            }
        };
        let s = role_s * vis_scale;
        roo_play_placements.push(Placement {
            id: format!("ambient-roo-play-{i}"),
            translation: [wx, gy + hop_y, wz],
            rotation: quat_from_yaw_pitch(ryaw, hop_pitch),
            scale: [s, s, s],
        });
    }

    AmbientEncounterUpdate {
        active: true,
        magpie_placements,
        magpie_clip,
        roo_graze_placements,
        roo_graze_clip,
        roo_play_placements,
        roo_play_clip,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_streamed_vibe_policy_and_preserves_defaults() {
        let src = r#"
            module ambient_encounters;
            let moving_horizon_m = 120.0;
            let idle_horizon_m = 360.0;
            let emerge_wildlife_after_s = 3.8;
            let magpie_slug = "ambient-gymnorhina-family";
        "#;
        let p = evaluate_vibe_policy(src);
        assert_eq!(p.moving_horizon_m, 120.0);
        assert_eq!(p.idle_horizon_m, 360.0);
        assert!((p.emerge_wildlife_after_s - 3.8).abs() < 1e-6);
        assert_eq!(p.magpie_slug, "ambient-gymnorhina-family");

        let fn_src = r#"
            module ambient_encounters;
            pure fn ambient_policy() -> Record {
                return {
                    moving_horizon_m: 150.0,
                    idle_horizon_m: 410.0,
                    emerge_wildlife_after_s: 3.2,
                    magpie_slug: "ambient-magpie-vibe-fn"
                };
            }
        "#;
        let p_fn = evaluate_vibe_policy(fn_src);
        assert_eq!(p_fn.moving_horizon_m, 150.0);
        assert_eq!(p_fn.idle_horizon_m, 410.0);
        assert!((p_fn.emerge_wildlife_after_s - 3.2).abs() < 1e-6);
        assert_eq!(p_fn.magpie_slug, "ambient-magpie-vibe-fn");
    }

    #[test]
    fn stillness_expands_horizon_and_camera_pan_keeps_wildlife_calm() {
        let mut st = SchedulerState::default();
        // Moving briskly keeps phase = Moving and emergence = 0
        let s0 = st.step(0.1, [0.0, 4.0, 0.0], 0.0, 0.0, 3.0, false);
        assert_eq!(s0.phase, ActivityPhase::Moving);
        assert_eq!(s0.encounter_emergence, 0.0);
        assert_eq!(species_horizon_m(&s0.policy, s0.phase), s0.policy.moving_horizon_m);

        // Pause for 2.5 s -> Calm
        for _ in 0..25 {
            st.step(0.1, [1.0, 4.0, 0.0], 0.0, 0.0, 0.0, false);
        }
        let s_calm = st.snapshot();
        assert_eq!(s_calm.phase, ActivityPhase::Calm);
        assert!(s_calm.should_prefetch_wildlife);
        assert_eq!(species_horizon_m(&s_calm.policy, s_calm.phase), s_calm.policy.calm_horizon_m);

        // Pause another 3.0 s while panning the camera gently -> wildlife still emerges!
        let mut yaw = 0.0_f32;
        for _ in 0..30 {
            yaw += 0.02;
            st.step(0.1, [1.0, 4.0, 0.0], yaw, 0.0, 0.0, false);
        }
        let s_idle = st.snapshot();
        assert_eq!(s_idle.phase, ActivityPhase::Idle);
        assert!(s_idle.encounter_emergence > 0.15);
        assert_eq!(
            adjust_lod_for_activity(LodLevel::Lod1, 9.5, s_idle.phase, &s_idle.policy, "tier-a", false),
            LodLevel::Lod0
        );
        assert_eq!(
            adjust_lod_for_activity(LodLevel::Lod1, 55.0, s_idle.phase, &s_idle.policy, "tier-a", false),
            LodLevel::Lod2
        );

        // Sprinting startles wildlife into smooth retreat (not instant pop)
        let prev_e = s_idle.encounter_emergence;
        let s_startled = st.step(0.2, [2.0, 4.0, 0.0], yaw, 0.0, 4.5, false);
        assert!(s_startled.encounter_emergence < prev_e);
        assert!(s_startled.encounter_emergence > 0.0);
    }

    #[test]
    fn ambient_encounter_places_kangaroos_and_magpie_family_on_dry_ground() {
        let mut st = SchedulerState::default();
        for _ in 0..80 {
            st.step(0.1, [-14.0, 4.4, 24.0], 0.0, 0.0, 0.0, false);
        }
        let snap = st.snapshot();
        assert!(snap.encounter_emergence > 0.5);
        let upd = compute_ambient_encounter_update(
            &snap,
            4.0,
            false,
            [-18.0, 25.0],
            [-18.0, 19.0],
            |_x, _z| 4.2,
        );
        assert!(upd.active);
        assert_eq!(upd.magpie_placements.len(), 4);
        assert_eq!(upd.roo_graze_placements.len(), 3);
        assert_eq!(upd.roo_play_placements.len(), 2);
        assert!(upd.magpie_placements[0].scale[0] > 0.8);
        assert!(upd.magpie_placements[2].scale[0] < upd.magpie_placements[0].scale[0]);
    }

    #[test]
    fn bounding_kangaroos_lift_at_mid_hop_and_land_cleanly_in_stance_and_rest() {
        let mut st = SchedulerState::default();
        for _ in 0..120 {
            st.step(0.1, [-14.0, 4.4, 24.0], 0.0, 0.0, 0.0, false);
        }
        let snap = st.snapshot();
        assert!((snap.encounter_emergence - 1.0).abs() < 1e-6);

        let gy = 4.2_f64;
        // Mid-hop: hop_cycles = 3.66 => hop_u = (0.66 - 0.36) / 0.60 = 0.5
        let anim_mid_hop = 3.66 * 0.667 - 1.5;
        let upd_mid = compute_ambient_encounter_update(
            &snap,
            anim_mid_hop,
            false,
            [100.0, 100.0],
            [110.0, 110.0],
            |_x, _z| gy,
        );
        assert_eq!(upd_mid.roo_play_clip, "active");
        for p in &upd_mid.roo_play_placements {
            assert!(
                p.translation[1] - gy >= 0.45,
                "expected mid-hop lift >= 0.45 m, got {}",
                p.translation[1] - gy
            );
        }

        // Ground-contact stance during active hop cycle: hop_cycles = 3.15 => hop_u = 0.0
        let anim_stance = 3.15 * 0.667 - 1.5;
        let upd_stance = compute_ambient_encounter_update(
            &snap,
            anim_stance,
            false,
            [100.0, 100.0],
            [110.0, 110.0],
            |_x, _z| gy,
        );
        assert_eq!(upd_stance.roo_play_clip, "active");
        for p in &upd_stance.roo_play_placements {
            assert!(
                (p.translation[1] - gy).abs() < 1e-9,
                "expected stance y == gy, got diff {}",
                p.translation[1] - gy
            );
        }

        // Rest pause: play_cycle_frac = 10.0 / 14.0 >= 0.58 => play_hopping == false
        let upd_rest = compute_ambient_encounter_update(
            &snap,
            8.5,
            false,
            [100.0, 100.0],
            [110.0, 110.0],
            |_x, _z| gy,
        );
        assert_eq!(upd_rest.roo_play_clip, "rest");
        for p in &upd_rest.roo_play_placements {
            assert!(
                (p.translation[1] - gy).abs() < 1e-9,
                "expected rest y == gy, got diff {}",
                p.translation[1] - gy
            );
        }
    }

    #[test]
    fn grazing_kangaroos_stay_planted_horizontally_during_stance() {
        let mut st = SchedulerState::default();
        // Step into mid-emergence (e < 0.99)
        for _ in 0..70 {
            st.step(0.1, [-14.0, 4.4, 24.0], 0.0, 0.0, 0.0, false);
        }
        let snap0 = st.snapshot();
        assert!(snap0.encounter_emergence > 0.2 && snap0.encounter_emergence < 0.8);

        // Both anim_s_0 and anim_s_1 lie in walk_idx = 2 stance (frac 0.02 -> 0.17, walk_u == 0.0)
        // with graze_walk_frac < 0.34.
        let anim_s_0 = 2.02 * 1.333 - 2.0;
        let dt = 0.20;
        let anim_s_1 = anim_s_0 + dt;

        let upd0 = compute_ambient_encounter_update(
            &snap0,
            anim_s_0,
            false,
            [100.0, 100.0],
            [110.0, 110.0],
            |_x, _z| 4.2,
        );
        let snap1 = st.step(dt, [-14.0, 4.4, 24.0], 0.0, 0.0, 0.0, false);
        assert!(snap1.encounter_emergence > snap0.encounter_emergence);
        let upd1 = compute_ambient_encounter_update(
            &snap1,
            anim_s_1,
            false,
            [100.0, 100.0],
            [110.0, 110.0],
            |_x, _z| 4.2,
        );
        for i in 0..3 {
            let dx = (upd1.roo_graze_placements[i].translation[0]
                - upd0.roo_graze_placements[i].translation[0])
                .abs();
            let dz = (upd1.roo_graze_placements[i].translation[2]
                - upd0.roo_graze_placements[i].translation[2])
                .abs();
            assert!(
                dx < 1e-6 && dz < 1e-6,
                "grazing kangaroo {i} slid horizontally during mid-emergence stance: dx={dx}, dz={dz}"
            );
        }

        // Also verify zero horizontal sliding once fully emerged (e == 1.0)
        for _ in 0..60 {
            st.step(0.1, [-14.0, 4.4, 24.0], 0.0, 0.0, 0.0, false);
        }
        let snap_full = st.snapshot();
        assert!((snap_full.encounter_emergence - 1.0).abs() < 1e-6);
        let upd_full_0 = compute_ambient_encounter_update(
            &snap_full,
            anim_s_0,
            false,
            [100.0, 100.0],
            [110.0, 110.0],
            |_x, _z| 4.2,
        );
        let upd_full_1 = compute_ambient_encounter_update(
            &snap_full,
            anim_s_1,
            false,
            [100.0, 100.0],
            [110.0, 110.0],
            |_x, _z| 4.2,
        );
        for i in 0..3 {
            let dx = (upd_full_1.roo_graze_placements[i].translation[0]
                - upd_full_0.roo_graze_placements[i].translation[0])
                .abs();
            let dz = (upd_full_1.roo_graze_placements[i].translation[2]
                - upd_full_0.roo_graze_placements[i].translation[2])
                .abs();
            assert!(
                dx < 1e-9 && dz < 1e-9,
                "grazing kangaroo {i} slid horizontally during fully-emerged stance: dx={dx}, dz={dz}"
            );
        }
    }
}
