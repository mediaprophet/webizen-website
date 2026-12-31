// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Proximity lazy-loading policy configuration and `.vibe` parser / `PoetSnapshot` evaluator.

use crate::runtime::verified_digest::VerifiedSha256;

pub const AMBIENT_VIBE_URL: &str = "/world/ambient-encounters.vibe";

/// Explicit SHA-256 binding state for ambient encounter `.10d` assets (`ENF-07`).
/// Prevents silent empty or `None` digests while allowing `.vibe` policy records
/// without inline pins to defer strictly to fail-closed catalog resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigestBinding {
    /// Verified non-zero SHA-256 digest declared by the `.vibe` policy.
    Pinned(VerifiedSha256),
    /// No inline digest in policy; caller MUST resolve from a signed cartridge or manifest.
    RequiresCatalogResolution,
}

impl DigestBinding {
    /// Return the pinned digest, or evaluate `fallback` for fail-closed catalog lookup.
    pub fn or_else<F: FnOnce() -> Option<VerifiedSha256>>(
        self,
        fallback: F,
    ) -> Option<VerifiedSha256> {
        match self {
            Self::Pinned(d) => Some(d),
            Self::RequiresCatalogResolution => fallback(),
        }
    }
}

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
    pub magpie_sha256: DigestBinding,

    pub kangaroo_graze_slug: String,
    pub kangaroo_graze_url: String,
    pub kangaroo_graze_sha256: DigestBinding,

    pub kangaroo_play_slug: String,
    pub kangaroo_play_url: String,
    pub kangaroo_play_sha256: DigestBinding,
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
            magpie_sha256: DigestBinding::RequiresCatalogResolution,

            kangaroo_graze_slug: String::new(),
            kangaroo_graze_url: String::new(),
            kangaroo_graze_sha256: DigestBinding::RequiresCatalogResolution,

            kangaroo_play_slug: String::new(),
            kangaroo_play_url: String::new(),
            kangaroo_play_sha256: DigestBinding::RequiresCatalogResolution,
        }
    }
}

fn parse_digest_binding(raw: &str) -> DigestBinding {
    match VerifiedSha256::from_hex(raw) {
        Ok(d) => DigestBinding::Pinned(d),
        Err(_) => DigestBinding::RequiresCatalogResolution,
    }
}

fn apply_policy_str_field(p: &mut ProximityPolicy, key: &str, str_val: &str) {
    match key {
        "magpie_slug" => p.magpie_slug = str_val.to_string(),
        "magpie_url" => p.magpie_url = str_val.to_string(),
        "magpie_sha256" => p.magpie_sha256 = parse_digest_binding(str_val),
        "kangaroo_graze_slug" => p.kangaroo_graze_slug = str_val.to_string(),
        "kangaroo_graze_url" => p.kangaroo_graze_url = str_val.to_string(),
        "kangaroo_graze_sha256" => p.kangaroo_graze_sha256 = parse_digest_binding(str_val),
        "kangaroo_play_slug" => p.kangaroo_play_slug = str_val.to_string(),
        "kangaroo_play_url" => p.kangaroo_play_url = str_val.to_string(),
        "kangaroo_play_sha256" => p.kangaroo_play_sha256 = parse_digest_binding(str_val),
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

#[cfg(feature = "qualia-runtime")]
thread_local! {
    static AMBIENT_POLICY_HOST: std::cell::RefCell<qualia_core_db::vibe_host::PoetSnapshot> =
        std::cell::RefCell::new(qualia_core_db::vibe_host::PoetSnapshot::default());
}

/// Evaluate `/world/ambient-encounters.vibe` via persistent `PoetSnapshot`
/// (`crate::policy::evaluate`) invoking `policy`, `ambient_policy`, `proximity_policy`,
/// or `ambient_encounters_policy`. Bare `let` text scraping is removed so VibeScript
/// execution is always genuine.
pub fn evaluate_vibe_policy(source: &str) -> ProximityPolicy {
    #[cfg(feature = "qualia-runtime")]
    if source.contains("fn ") {
        return AMBIENT_POLICY_HOST.with(|cell| {
            let mut host = cell.borrow_mut();
            for entry_fn in [
                "policy",
                "ambient_policy",
                "proximity_policy",
                "ambient_encounters_policy",
            ] {
                if !source.contains(entry_fn) {
                    continue;
                }
                if let Ok(serde_json::Value::Object(map)) =
                    crate::policy::evaluate(&mut host, source, entry_fn, &[])
                {
                    let mut p = ProximityPolicy::default();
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
            ProximityPolicy::default()
        });
    }
    let _ = source;
    ProximityPolicy::default()
}

/// Backwards-compatible alias delegating strictly to [`evaluate_vibe_policy`]
/// (zero `let` line scraping).
pub fn parse_vibe_policy(source: &str) -> ProximityPolicy {
    evaluate_vibe_policy(source)
}
