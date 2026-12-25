//! Proximity lazy-loading policy configuration and `.vibe` parser / `PoetSnapshot` evaluator.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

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
