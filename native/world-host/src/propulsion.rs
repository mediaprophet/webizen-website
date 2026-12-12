//! Generic Multi-Regime Craft Conversion & Propulsion Kinematics (`L1` -> `L0` Continuum).
//!
//! Provides asset-agnostic kinematics, smooth conversion state machines, and visual
//! attachment envelopes across four propulsion regimes:
//! 1. [`PropulsionStage::GroundDrive`] — 4-wheel or ground suspension rig (`VehicleRig`).
//! 2. [`PropulsionStage::AtmosphericThrusters`] — Sub-Kármán aerodynamic/chemical thrusters.
//! 3. [`PropulsionStage::IonThrusters`] — Exoatmospheric Hall-effect ion thrusters (`>= karman_line_m`).
//! 4. [`PropulsionStage::MetricWarp`] — Distance-adaptive Alcubierre spacetime warp cruise (`>= min_warp_altitude_m`).
//!
//! Specific craft identities, attachment `.10d` URLs/slugs, conversion timings, and altitude
//! thresholds are authored in VibeScript (`/world/craft-propulsion.vibe`) and deserialized into
//! [`CraftPropulsionSpec`] via `PoetSnapshot` (`crate::policy::evaluate`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Default Kármán line altitude (`80 km` = `80,000 m`) where atmospheric thrusters
/// transition automatically to exoatmospheric Hall-effect ion thrusters.
pub const DEFAULT_KARMAN_LINE_ALTITUDE_M: f64 = 80_000.0;

/// Default minimum terrain/obstacle clearance altitude (`2.5 km` = `2,500 m`) required to engage metric warp.
pub const DEFAULT_MIN_WARP_ALTITUDE_M: f64 = 2_500.0;

/// Serializable specification for a convertible ground-to-orbit craft, authored in VibeScript
/// (`/world/craft-propulsion.vibe`) and evaluated via `PoetSnapshot`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CraftPropulsionSpec {
    pub craft_slug: String,
    pub craft_did: String,
    pub display_name: String,
    pub chassis_asset_prefix: String,
    pub baked_origin: [f64; 3],
    pub baked_yaw_rad: f64,
    pub conversion_duration_s: f64,
    pub warp_transition_s: f64,
    pub hover_clearance_m: f64,
    pub karman_line_m: f64,
    pub min_warp_altitude_m: f64,
    pub pods_slug: String,
    pub pods_url: String,
    pub ion_plume_slug: String,
    pub ion_plume_url: String,
    pub warp_bubble_slug: String,
    pub warp_bubble_url: String,
    pub nav_guide_slug: String,
    pub nav_guide_url: String,
}

impl Default for CraftPropulsionSpec {
    fn default() -> Self {
        Self::fallback_road_to_orbit_wagon()
    }
}

impl CraftPropulsionSpec {
    /// Offline deterministic fallback matching `/world/craft-propulsion.vibe` before async `.vibe` boot completes.
    pub fn fallback_road_to_orbit_wagon() -> Self {
        Self {
            craft_slug: "car-passat-b7-aero".into(),
            craft_did: "did:q42:design:convertible_aero_wagon".into(),
            display_name: "Aero-Orbital Wagon".into(),
            chassis_asset_prefix: "car-passat-b7--".into(),
            baked_origin: [-25.5, 4.490922, 29.3],
            baked_yaw_rad: -0.12,
            conversion_duration_s: 0.85,
            warp_transition_s: 0.45,
            hover_clearance_m: 0.62,
            karman_line_m: DEFAULT_KARMAN_LINE_ALTITUDE_M,
            min_warp_altitude_m: DEFAULT_MIN_WARP_ALTITUDE_M,
            pods_slug: "passat-mib-pods".into(),
            pods_url: "/poiesis/station-wagon-field-car/dist/variants/passat-mib-pods.10d".into(),
            ion_plume_slug: "passat-ion-plume".into(),
            ion_plume_url: "/poiesis/station-wagon-field-car/dist/variants/passat-ion-plume.10d".into(),
            warp_bubble_slug: "passat-warp-bubble".into(),
            warp_bubble_url: "/poiesis/station-wagon-field-car/dist/variants/passat-warp-bubble.10d".into(),
            nav_guide_slug: "passat-nav-guide".into(),
            nav_guide_url: "/poiesis/station-wagon-field-car/dist/variants/passat-nav-guide.10d".into(),
        }
    }

    pub fn attachment_assets(&self) -> [(&str, &str); 4] {
        [
            (&self.pods_slug, &self.pods_url),
            (&self.ion_plume_slug, &self.ion_plume_url),
            (&self.warp_bubble_slug, &self.warp_bubble_url),
            (&self.nav_guide_slug, &self.nav_guide_url),
        ]
    }

    pub fn matches_playable_id(&self, candidate: &str) -> bool {
        let t = candidate.trim();
        t.eq_ignore_ascii_case(&self.craft_slug)
            || t.eq_ignore_ascii_case(&self.craft_did)
            || t.eq_ignore_ascii_case("car-passat-b7-mib")
            || t.eq_ignore_ascii_case("did:q42:design:car_passat_b7_mib")
    }
}

/// Four-stage propulsion progression from terrestrial ground suspension to interplanetary metric warp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PropulsionStage {
    /// Standard ground suspension (`VehicleRig`).
    #[default]
    GroundDrive,
    /// Below Kármán line: atmospheric aero-chemical thrusters.
    AtmosphericThrusters,
    /// Above Kármán line (sub-warp): collimated Hall-effect ion thrusters.
    IonThrusters,
    /// Engaged above `min_warp_altitude_m`: Alcubierre spacetime metric warp bubble.
    MetricWarp,
}

impl PropulsionStage {
    pub const fn as_str(self) -> &'static str {
        match self {
            PropulsionStage::GroundDrive => "ground-drive",
            PropulsionStage::AtmosphericThrusters => "atmospheric-thrusters",
            PropulsionStage::IonThrusters => "ion-thrusters",
            PropulsionStage::MetricWarp => "metric-warp",
        }
    }

    pub const fn hud_label(self) -> &'static str {
        match self {
            PropulsionStage::GroundDrive => "Road Drive",
            PropulsionStage::AtmosphericThrusters => "Atmo Thrusters",
            PropulsionStage::IonThrusters => "Xenon Ion Drive",
            PropulsionStage::MetricWarp => "Alcubierre Warp",
        }
    }

    pub const fn short_gear_badge(self) -> &'static str {
        match self {
            PropulsionStage::GroundDrive => "D",
            PropulsionStage::AtmosphericThrusters => "THR",
            PropulsionStage::IonThrusters => "ION",
            PropulsionStage::MetricWarp => "WRP",
        }
    }
}

/// Smooth cubic Hermite ease `3t^2 - 2t^3` on `[0, 1]`.
#[inline]
pub fn smooth01(t: f64) -> f64 {
    let c = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    c * c * (3.0 - 2.0 * c)
}

/// Select the active [`PropulsionStage`] from conversion state, altitude, warp request, and spec thresholds.
pub fn resolve_propulsion_stage_with_thresholds(
    flight_craft_active: bool,
    altitude_m: f64,
    warp_engaged: bool,
    karman_line_m: f64,
    min_warp_altitude_m: f64,
) -> PropulsionStage {
    if !flight_craft_active {
        return PropulsionStage::GroundDrive;
    }
    let alt = if altitude_m.is_finite() {
        altitude_m.max(0.0)
    } else {
        0.0
    };
    let warp_floor = if min_warp_altitude_m.is_finite() && min_warp_altitude_m > 0.0 {
        min_warp_altitude_m
    } else {
        DEFAULT_MIN_WARP_ALTITUDE_M
    };
    let karman = if karman_line_m.is_finite() && karman_line_m > 0.0 {
        karman_line_m
    } else {
        DEFAULT_KARMAN_LINE_ALTITUDE_M
    };
    if warp_engaged && alt >= warp_floor {
        PropulsionStage::MetricWarp
    } else if alt >= karman {
        PropulsionStage::IonThrusters
    } else {
        PropulsionStage::AtmosphericThrusters
    }
}

/// Convenience wrapper using default Kármán (`80 km`) and warp floor (`2.5 km`) thresholds.
pub fn resolve_propulsion_stage(
    flight_craft_active: bool,
    altitude_m: f64,
    warp_engaged: bool,
) -> PropulsionStage {
    resolve_propulsion_stage_with_thresholds(
        flight_craft_active,
        altitude_m,
        warp_engaged,
        DEFAULT_KARMAN_LINE_ALTITUDE_M,
        DEFAULT_MIN_WARP_ALTITUDE_M,
    )
}

/// True 3D flight speed (`m/s`) across Atmospheric Thrusters, Ion Thrusters,
/// and distance-adaptive Metric Warp (`nearest_surface_dist_m` throttles near celestial bodies).
pub fn stage_flight_speed_mps(
    stage: PropulsionStage,
    altitude_m: f64,
    nearest_surface_dist_m: f64,
    sprint_boost: bool,
) -> f64 {
    let alt = if altitude_m.is_finite() {
        altitude_m.max(0.0)
    } else {
        0.0
    };
    let boost = if sprint_boost { 2.2 } else { 1.0 };
    match stage {
        PropulsionStage::GroundDrive => 0.0,
        PropulsionStage::AtmosphericThrusters => {
            let base = 22.0 + 0.018 * alt + 0.0035 * alt * (1.0 + alt / 1_000.0).ln();
            (base * boost).clamp(18.0, 4_200.0)
        }
        PropulsionStage::IonThrusters => {
            let d = if nearest_surface_dist_m.is_finite() {
                nearest_surface_dist_m.max(10_000.0)
            } else {
                1_000_000.0
            };
            let adaptive = (d * 0.14).clamp(35_000.0, 1_800_000.0);
            (adaptive * boost).clamp(25_000.0, 3_800_000.0)
        }
        PropulsionStage::MetricWarp => {
            let d = if nearest_surface_dist_m.is_finite() {
                nearest_surface_dist_m.max(50_000.0)
            } else {
                1.5e11
            };
            let warp_v = (d * 1.15).clamp(2_500_000.0, 900_000_000.0);
            (warp_v * if sprint_boost { 1.65 } else { 1.0 }).clamp(2_500_000.0, 1_485_000_000.0)
        }
    }
}

/// Mechanical aero-pod deployment scale `[sx, sy, sz]` as `conversion_t` animates `0.0 -> 1.0`.
/// Returns `None` when stowed (`conversion_t <= 0.005`) so pods remain hidden in GroundDrive.
pub fn conversion_pods_scale(conversion_t: f64) -> Option<[f64; 3]> {
    let s = smooth01(conversion_t);
    if s <= 0.005 {
        return None;
    }
    Some([0.22 + 0.78 * s, 0.28 + 0.72 * s, 0.42 + 0.58 * s])
}

/// Hall-effect ion plume scale `[sx, sy, sz]` when `IonThrusters` or `MetricWarp` is active.
pub fn ion_plume_scale(
    stage: PropulsionStage,
    conversion_t: f64,
    throttle_active: bool,
    sprint_boost: bool,
    clock_s: f64,
) -> Option<[f64; 3]> {
    if conversion_t < 0.35 {
        return None;
    }
    let stage_gain = match stage {
        PropulsionStage::IonThrusters => 1.0,
        PropulsionStage::MetricWarp => 0.55,
        _ => return None,
    };
    let base_z = if sprint_boost {
        1.48
    } else if throttle_active {
        1.12
    } else {
        0.52
    };
    let flicker = if clock_s.is_finite() {
        1.0 + 0.05 * (clock_s * 34.0).sin() + 0.03 * (clock_s * 57.0).cos()
    } else {
        1.0
    };
    let r = (0.86 + 0.16 * if throttle_active { 1.0 } else { 0.0 }) * stage_gain;
    Some([r, r, (base_z * stage_gain * flicker).clamp(0.28, 1.85)])
}

/// Metric warp bubble `[sx, sy, sz]` and longitudinal phase spin angle (`rad`).
pub fn warp_bubble_scale_and_spin(warp_bubble_t: f64, clock_s: f64) -> Option<([f64; 3], f64)> {
    let s = smooth01(warp_bubble_t);
    if s <= 0.01 {
        return None;
    }
    let t = if clock_s.is_finite() { clock_s } else { 0.0 };
    let pulse_xy = 1.0 + 0.045 * (t * 9.5).sin();
    let stretch_z = 1.0 + 0.08 * (t * 6.2).cos();
    let spin_rad = (t * 2.4).rem_euclid(TAU);
    Some(([s * pulse_xy, s * pulse_xy, s * stretch_z], spin_rad))
}

/// Generic stateful controller for any convertible road-to-orbit craft.
#[derive(Clone, Debug)]
pub struct ConvertibleCraftState {
    pub spec: CraftPropulsionSpec,
    pub flight_enabled: bool,
    pub conversion_t: f64,
    pub warp_engaged: bool,
    pub warp_bubble_t: f64,
    /// True 64-bit space coordinates `[x, y, z]` in metres (`PlanetaryWgs84` ECEF or `HeliocentricIcrf`).
    pub space_pos_m: [f64; 3],
    pub space_seeded_for_heliocentric: bool,
    pub space_seeded_for_planetary: bool,
    pub bank_roll_rad: f64,
}

impl Default for ConvertibleCraftState {
    fn default() -> Self {
        Self::new(CraftPropulsionSpec::default())
    }
}

impl ConvertibleCraftState {
    pub fn new(spec: CraftPropulsionSpec) -> Self {
        Self {
            spec,
            flight_enabled: false,
            conversion_t: 0.0,
            warp_engaged: false,
            warp_bubble_t: 0.0,
            space_pos_m: [0.0, 0.0, 0.0],
            space_seeded_for_heliocentric: false,
            space_seeded_for_planetary: false,
            bank_roll_rad: 0.0,
        }
    }

    pub fn apply_vibe_spec(&mut self, spec: CraftPropulsionSpec) {
        self.spec = spec;
    }

    pub fn resolve_stage(&self, any_space_craft_active: bool, altitude_m: f64) -> PropulsionStage {
        resolve_propulsion_stage_with_thresholds(
            any_space_craft_active,
            altitude_m,
            self.warp_engaged,
            self.spec.karman_line_m,
            self.spec.min_warp_altitude_m,
        )
    }

    /// Smoothly advance conversion (`0 <-> 1`) and warp bubble (`0 <-> 1`) timers.
    pub fn step_timers(&mut self, dt_s: f64, altitude_m: f64, any_space_craft_active: bool) {
        let dt = if dt_s.is_finite() {
            dt_s.clamp(0.0, 0.1)
        } else {
            return;
        };
        let conv_dur = self.spec.conversion_duration_s.max(0.05);
        let target_conv = if self.flight_enabled { 1.0 } else { 0.0 };
        let conv_rate = dt / conv_dur;
        if self.conversion_t < target_conv {
            self.conversion_t = (self.conversion_t + conv_rate).min(1.0);
        } else if self.conversion_t > target_conv {
            self.conversion_t = (self.conversion_t - conv_rate).max(0.0);
        }

        let warp_floor = self.spec.min_warp_altitude_m.max(100.0);
        if !any_space_craft_active || altitude_m < warp_floor {
            self.warp_engaged = false;
        }
        let target_warp =
            if self.warp_engaged && any_space_craft_active && altitude_m >= warp_floor {
                1.0
            } else {
                0.0
            };
        let warp_dur = self.spec.warp_transition_s.max(0.05);
        let warp_rate = dt / warp_dur;
        if self.warp_bubble_t < target_warp {
            self.warp_bubble_t = (self.warp_bubble_t + warp_rate).min(1.0);
        } else if self.warp_bubble_t > target_warp {
            self.warp_bubble_t = (self.warp_bubble_t - warp_rate).max(0.0);
        }
    }

    pub fn hover_offset_m(&self, clock_s: f64) -> f64 {
        let s = smooth01(self.conversion_t);
        if s <= 0.001 {
            return 0.0;
        }
        let bob = if clock_s.is_finite() {
            0.045 * (clock_s * 2.6).sin()
        } else {
            0.0
        };
        s * (self.spec.hover_clearance_m + bob)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn propulsion_stages_progress_from_ground_to_atmo_to_ion_to_warp() {
        assert_eq!(
            resolve_propulsion_stage(false, 0.0, false),
            PropulsionStage::GroundDrive
        );
        assert_eq!(
            resolve_propulsion_stage(true, 120.0, false),
            PropulsionStage::AtmosphericThrusters
        );
        assert_eq!(
            resolve_propulsion_stage(true, 500.0, true),
            PropulsionStage::AtmosphericThrusters
        );
        assert_eq!(
            resolve_propulsion_stage(true, 95_000.0, false),
            PropulsionStage::IonThrusters
        );
        assert_eq!(
            resolve_propulsion_stage(true, 95_000.0, true),
            PropulsionStage::MetricWarp
        );
    }

    #[test]
    fn convertible_craft_timers_and_vibe_spec_roundtrip() {
        let spec = CraftPropulsionSpec::default();
        let json_val = serde_json::to_value(&spec).expect("serialize spec");
        let parsed: CraftPropulsionSpec = serde_json::from_value(json_val).expect("deserialize spec");
        assert_eq!(parsed, spec);

        let mut st = ConvertibleCraftState::new(parsed);
        assert!(conversion_pods_scale(st.conversion_t).is_none());
        st.flight_enabled = true;
        st.warp_engaged = true;
        for _ in 0..20 {
            st.step_timers(0.05, 120_000.0, true);
        }
        assert!((st.conversion_t - 1.0).abs() < 1e-6);
        assert!((st.warp_bubble_t - 1.0).abs() < 1e-6);
        let pods = conversion_pods_scale(st.conversion_t).expect("deployed pods");
        assert!((pods[0] - 1.0).abs() < 1e-6);
        let (wb_scale, _) = warp_bubble_scale_and_spin(st.warp_bubble_t, 1.0).expect("warp bubble");
        assert!(wb_scale[0] > 0.9);
    }

    #[test]
    fn warp_speed_reaches_interplanetary_au_scale_and_throttles_near_planets() {
        let deep_space = stage_flight_speed_mps(
            PropulsionStage::MetricWarp,
            12_500_000.0,
            1.5e11,
            false,
        );
        let approach = stage_flight_speed_mps(
            PropulsionStage::MetricWarp,
            12_500_000.0,
            100_000.0,
            false,
        );
        assert!(deep_space > 2.99e8, "deep space warp should exceed 1c");
        assert!(approach < deep_space * 0.05, "warp should throttle near planet");
    }
}
