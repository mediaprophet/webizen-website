// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Guided Ecological Tour Stops, Field Guide Discovery state,
//! deterministic solar/lunar ephemeris 6-band Rayleigh/Mie/Ozone atmosphere,
//! bitemporal Strata 0-3 clock, and Streaming Status Pill formatter.

use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EcologicalTourStop {
    pub id: &'static str, pub title: &'static str, pub zone_label: &'static str,
    pub target: [f32; 3], pub yaw: f32, pub pitch: f32, pub zoom: f32,
    pub movement_mode: &'static str, pub activate_rhizosphere: bool, pub ocs_regime: &'static str,
    pub altitude_m: Option<f64>, pub focus_species_slug: Option<&'static str>, pub summary_en_au: &'static str,
}

pub const ECOLOGICAL_TOUR_STOPS: &[EcologicalTourStop] = &[
    EcologicalTourStop {
        id: "campsite-clearing", title: "Campsite Clearing", zone_label: "(-22, 28) · Local ENU",
        target: [-16.0, 6.6, 22.0], yaw: 0.78, pitch: 0.28, zoom: 23.0,
        movement_mode: "observe", activate_rhizosphere: false, ocs_regime: "LocalEnu",
        altitude_m: None, focus_species_slug: None,
        summary_en_au: "Campsite Clearing at (-22, 28) in the Local ENU frame — solar arrays, field desk, and overland party.",
    },
    EcologicalTourStop {
        id: "platypus-creek", title: "River Red Gum & Platypus Creek", zone_label: "Riparian zone",
        target: [16.8, 2.2, 18.3], yaw: 0.45, pitch: 0.24, zoom: 12.0,
        movement_mode: "walk", activate_rhizosphere: false, ocs_regime: "LocalEnu",
        altitude_m: None, focus_species_slug: Some("ornithorhynchus-anatinus"),
        summary_en_au: "Riparian corridor where River Red Gums anchor shaded pools for foraging Platypus.",
    },
    EcologicalTourStop {
        id: "mountain-ash-canopy", title: "Mountain Ash Canopy", zone_label: "Montane slope",
        target: [-67.4, 14.5, -60.1], yaw: 0.55, pitch: 0.22, zoom: 18.0,
        movement_mode: "walk", activate_rhizosphere: false, ocs_regime: "LocalEnu",
        altitude_m: None, focus_species_slug: Some("eucalyptus-regnans"),
        summary_en_au: "Cool temperate wet-sclerophyll gully rising toward tall Mountain Ash and Koala canopy habitat.",
    },
    EcologicalTourStop {
        id: "rhizosphere-xray", title: "Rhizosphere X-Ray", zone_label: "Subterranean .10d + .emf",
        target: [6.7, 2.5, -19.9], yaw: 0.35, pitch: 0.34, zoom: 14.0,
        movement_mode: "walk", activate_rhizosphere: true, ocs_regime: "LocalEnu",
        altitude_m: None, focus_species_slug: Some("eucalyptus-camaldulensis"),
        summary_en_au: "Rhizosphere & Mycelium X-Ray lens active: terrain cutaway reveals root architecture and 0.1-50 Hz bio-electric fluxes.",
    },
    EcologicalTourStop {
        id: "kangaroo-meadow", title: "Kangaroo Meadow", zone_label: "Woodland clearing",
        target: [86.1, 13.8, 30.7], yaw: 0.90, pitch: 0.20, zoom: 14.0,
        movement_mode: "walk", activate_rhizosphere: false, ocs_regime: "LocalEnu",
        altitude_m: None, focus_species_slug: Some("macropus-giganteus"),
        summary_en_au: "Grassy box-gum woodland clearing on the eastern slope where Eastern Grey Kangaroos graze.",
    },
    EcologicalTourStop {
        id: "community-grounds", title: "Cotter & Community Grounds", zone_label: "Downstream river terrace",
        target: [52.0, 4.2, 148.0], yaw: -0.85, pitch: 0.24, zoom: 22.0,
        movement_mode: "observe", activate_rhizosphere: false, ocs_regime: "LocalEnu",
        altitude_m: None, focus_species_slug: None,
        summary_en_au: "Community Grounds along the Cotter River reach — cooperative camp bays, solar microgrid, living water, and five historical epochs.",
    },
    EcologicalTourStop {
        id: "star-taxi-pad", title: "Star Taxi Pad", zone_label: "Space Camp clearing",
        target: [-18.0, 5.5, 31.0], yaw: 0.35, pitch: 0.20, zoom: 11.5,
        movement_mode: "walk", activate_rhizosphere: false, ocs_regime: "LocalEnu",
        altitude_m: None, focus_species_slug: None,
        summary_en_au: "Star Taxi pad beside the Field Studio clearing — press E to board the cabin and ascend from bushland to orbit.",
    },
    EcologicalTourStop {
        id: "earth-solar-orbit", title: "Earth & Solar Orbit", zone_label: "Solar System · 12,500 km",
        target: [0.0, 12_500_000.0, 0.0], yaw: 0.0, pitch: 0.22, zoom: 18.0,
        movement_mode: "fly", activate_rhizosphere: false, ocs_regime: "HeliocentricIcrf",
        altitude_m: Some(12_500_000.0), focus_species_slug: None,
        summary_en_au: "Earth globe and Solar System vantage — explore Earth, Moon, Sun, Mars, Jupiter, Saturn, and the Orbital Roadster exhibit.",
    },
];

pub fn find_tour_stop(id: &str) -> Option<&'static EcologicalTourStop> {
    let mut raw = id.trim();
    if let Some((before_q, _)) = raw.split_once('?') { raw = before_q; }
    if let Some((before_h, _)) = raw.split_once('#') { raw = before_h; }
    raw = raw.trim().trim_matches('/');
    let lower = raw.to_ascii_lowercase();
    for prefix in [
        "qualia://spatial/webizen/", "qualia://construct/webizen/",
        "qualia://webizen/", "https://webizen.au/p/", "https://webizen.au/",
    ] {
        if lower.starts_with(prefix) { raw = raw[prefix.len()..].trim_matches('/'); break; }
    }
    if (raw.starts_with("http://") || raw.starts_with("https://"))
        && raw.split_once("://").and_then(|(_, r)| r.split_once('/')).is_some()
    {
        if let Some((_, after_scheme)) = raw.split_once("://") {
            if let Some((_, path_part)) = after_scheme.split_once('/') { raw = path_part.trim_matches('/'); }
        }
    }
    if let Some(after_p) = raw.strip_prefix("p/") { raw = after_p.trim_matches('/'); }
    let canonical = match raw {
        "field-studio" | "cotter-field-studio" | "field-studio/riparian-creek" => "campsite-clearing",
        "cotter" | "cotter-corridor/community-grounds" | "m1/community-grounds"
        | "skid-plant" | "cotter-corridor/skid-plant"
        | "living-water" | "cotter-corridor/living-water" => "community-grounds",
        "river-pontoon" | "cotter-corridor/river-pontoon" => "platypus-creek",
        "field-studio/star-taxi-pad" | "m2/star-taxi-pad" => "star-taxi-pad",
        "earth-orbit" | "heliosphere/earth-orbit" | "heliosphere" | "saturn" | "heliosphere/saturn" => "earth-solar-orbit",
        other => other,
    };
    ECOLOGICAL_TOUR_STOPS.iter().find(|stop| stop.id == canonical)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldGuideDiscovery { pub discovered: BTreeSet<String>, pub total_species: usize }
impl FieldGuideDiscovery {
    pub fn new(total_species: usize) -> Self {
        Self { discovered: BTreeSet::new(), total_species }
    }
    pub fn set_total_species(&mut self, total: usize) { self.total_species = total; }
    pub fn mark_discovered(&mut self, slug: &str) -> bool {
        let clean = slug.trim();
        if clean.is_empty() { return false; }
        self.discovered.insert(clean.to_string())
    }
    pub fn is_discovered(&self, slug: &str) -> bool { self.discovered.contains(slug.trim()) }
    pub fn discovered_count(&self) -> usize {
        if self.total_species == 0 { 0 } else { self.discovered.len().min(self.total_species) }
    }
    pub fn badge_label(&self) -> String {
        if self.total_species == 0 {
            "Loading species catalog…".to_string()
        } else {
            format!("Discovered {} / {} species", self.discovered_count(), self.total_species)
        }
    }
}

pub const ORBITAL_STARFIELD_ALTITUDE_M: f64 = 10_000.0;
pub const COTTER_DEFAULT_LAT_DEG: f64 = -35.325_045;
pub const COTTER_DEFAULT_LON_DEG: f64 = 148.951_647;
// Verified 2026-10-15 AEST (UTC+10) timestamps at Cotter Bend (-35.325045, 148.951647).
pub const REF_UTC_DAWN_S: f64 = 1_792_008_900.0;        // 2026-10-14T20:15:00Z (06:15 AEST, el +9.89 deg E)
pub const REF_UTC_MIDDAY_S: f64 = 1_792_031_400.0;      // 2026-10-15T02:30:00Z (12:30 AEST, el +61.64 deg)
pub const REF_UTC_GOLDEN_HOUR_S: f64 = 1_792_050_300.0; // 2026-10-15T07:45:00Z (17:45 AEST, el +5.95 deg W)
pub const REF_UTC_DUSK_S: f64 = 1_792_053_000.0;        // 2026-10-15T08:30:00Z (18:30 AEST, el -3.09 deg twilight)
pub const REF_UTC_NIGHT_S: f64 = 1_792_067_400.0;       // 2026-10-15T12:30:00Z (22:30 AEST, el -42.17 deg night)

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimeOfDayPreset { Dawn, Midday, GoldenHour, Dusk }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtmosphereLightingSpec {
    pub id: &'static str, pub label: &'static str, pub sky_preset: u32,
    pub clear_color: [f64; 4], pub sun: [f32; 5], pub exposure_ev: f32,
    pub starfield_active: bool, pub description_en_au: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolarLunarEphemeris {
    pub lat_deg: f64, pub lon_deg: f64, pub utc_unix_s: f64,
    pub solar_elevation_deg: f64, pub solar_azimuth_deg: f64, pub sun_dir_enu: [f32; 3],
    pub lunar_phase_rad: f32, pub lunar_zenith_rad: f32, pub lunar_dir_enu: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtmosphereVibeTuning {
    pub turbidity: Option<f32>,
    pub ozone_du: Option<f32>,
    pub haze_strength: Option<f32>,
    pub warmth_bias: Option<f32>,
    pub exposure_ev: Option<f32>,
}

impl Default for AtmosphereVibeTuning {
    fn default() -> Self {
        Self { turbidity: None, ozone_du: None, haze_strength: None, warmth_bias: None, exposure_ev: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EphemerisAtmosphereState {
    pub ephemeris: SolarLunarEphemeris, pub lighting: AtmosphereLightingSpec,
    pub spectral_bands_w_m2_sr: [f32; 6], pub par_umol_m2_s: f32,
    pub degree_of_linear_polarization: f32, pub cloud_cover_01: f32,
    pub zenith_sky_mag: f32, pub r_over_b_ratio: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BitemporalStrataClock {
    pub valid_time_tai_s: i64, pub tx_time_s: i64, pub branch_q: u16, pub valid_year: f64,
    pub stratum0_geology_active: bool, pub stratum1_fluvial_climate_factor: f32,
    pub stratum2_biosphere_ontogeny_01: f32, pub stratum3_earthworks_mode03_weight_01: f32,
}

impl BitemporalStrataClock {
    pub fn from_earth_clock(clock: crate::runtime::plenum_world::BitemporalEarthClock) -> Self {
        use crate::runtime::plenum_world::ScenarioBranch;
        let branch_q = match clock.scenario_branch {
            ScenarioBranch::EmpiricalBaseline => 0, ScenarioBranch::CooperativeCommons2050 => 1,
            ScenarioBranch::DroughtStressRegime => 2, ScenarioBranch::StormFloodRegime => 3,
            ScenarioBranch::Counterfactual(q) => q,
        };
        let fluvial = match branch_q { 2 => 0.58, 3 => 1.48, _ => 1.0 };
        Self {
            valid_time_tai_s: clock.valid_time_tai_s(), tx_time_s: clock.transaction_unix_s,
            branch_q, valid_year: clock.valid_year, stratum0_geology_active: true,
            stratum1_fluvial_climate_factor: fluvial,
            stratum2_biosphere_ontogeny_01: ((clock.valid_year - 1788.0) / 262.0).clamp(0.0, 1.0) as f32,
            stratum3_earthworks_mode03_weight_01: ((clock.valid_year - 1913.0) / 113.0).clamp(0.0, 1.0) as f32,
        }
    }
    pub fn is_coherent(&self) -> bool {
        self.stratum0_geology_active && self.valid_year.is_finite()
            && self.stratum1_fluvial_climate_factor > 0.0
            && (0.0..=1.0).contains(&self.stratum2_biosphere_ontogeny_01)
            && (0.0..=1.0).contains(&self.stratum3_earthworks_mode03_weight_01)
    }
}

/// Deterministic J2000 solar/lunar ephemeris from explicit `(lat_deg, lon_deg, utc_unix_s)`.
pub fn compute_solar_lunar_ephemeris(lat_deg: f64, lon_deg: f64, utc_unix_s: f64) -> SolarLunarEphemeris {
    let (lat, lon) = (lat_deg.clamp(-89.5, 89.5), lon_deg.clamp(-180.0, 180.0));
    let d = (utc_unix_s / 86_400.0) - 10_957.5;
    let m_rad = (357.528 + 0.985_600_3 * d).rem_euclid(360.0).to_radians();
    let lam = ((280.460 + 0.985_647_4 * d).rem_euclid(360.0) + 1.915 * m_rad.sin() + 0.020 * (2.0 * m_rad).sin()).to_radians();
    let eps = (23.439 - 0.000_000_4 * d).to_radians();
    let decl = (eps.sin() * lam.sin()).clamp(-1.0, 1.0).asin();
    let ra = (eps.cos() * lam.sin()).atan2(lam.cos());
    let gmst = (280.460_618_37 + 360.985_647_366_29 * d).rem_euclid(360.0);
    let ha = (gmst + lon).rem_euclid(360.0).to_radians() - ra;
    let lat_r = lat.to_radians();
    let el = (lat_r.sin() * decl.sin() + lat_r.cos() * decl.cos() * ha.cos()).clamp(-1.0, 1.0).asin();
    let az = (-ha.sin() * decl.cos()).atan2(lat_r.cos() * decl.sin() - lat_r.sin() * decl.cos() * ha.cos()).to_degrees().rem_euclid(360.0);
    let az_r = az.to_radians();
    let sun_dir_enu = [(el.cos() * az_r.sin()) as f32, el.sin() as f32, (el.cos() * az_r.cos()) as f32];
    let synodic_frac = ((d - 5.1) / 29.530_588_853).rem_euclid(1.0);
    let lunar_phase_rad = ((synodic_frac - 0.5).abs() * 2.0 * core::f64::consts::PI) as f32;
    let l_ha = ha - synodic_frac * core::f64::consts::TAU;
    let l_el = (lat_r.sin() * (-decl * 0.6).sin() + lat_r.cos() * (-decl * 0.6).cos() * l_ha.cos()).clamp(-1.0, 1.0).asin();
    let l_az = (-l_ha.sin()).atan2(lat_r.cos() * (-l_ha.cos()));
    SolarLunarEphemeris {
        lat_deg: lat, lon_deg: lon, utc_unix_s, solar_elevation_deg: el.to_degrees(),
        solar_azimuth_deg: az, sun_dir_enu, lunar_phase_rad,
        lunar_zenith_rad: (core::f64::consts::FRAC_PI_2 - l_el).clamp(0.0, 1.55) as f32,
        lunar_dir_enu: [(l_el.cos() * l_az.sin()) as f32, l_el.sin() as f32, (l_el.cos() * l_az.cos()) as f32],
    }
}

/// Evaluate 6-band Rayleigh/Mie/Ozone sky + Krisciunas-Schaefer nocturnal sky + dynamic clouds,
/// modulated by optional live VibeScript atmospheric tuning parameters.
pub fn evaluate_ephemeris_atmosphere_tuned(
    lat_deg: f64, lon_deg: f64, utc_unix_s: f64, altitude_m: f64,
    cloud_cover_01: f32, tuning: AtmosphereVibeTuning,
) -> EphemerisAtmosphereState {
    use biosphere_authoring_forge::{
        BrewsterNocturnalSky, eval_brewster_polarization_and_nocturnal_sky,
        evaluate_spectral_sky_dome_and_polarization_zero_heap,
    };
    let eph = compute_solar_lunar_ephemeris(lat_deg, lon_deg, utc_unix_s);
    let cloud = cloud_cover_01.clamp(0.0, 1.0);
    let turbidity = tuning.turbidity.unwrap_or(1.6 + 4.8 * cloud).clamp(1.1, 10.0);
    let ozone_du = tuning.ozone_du.unwrap_or(305.0).clamp(180.0, 480.0);
    let haze = tuning.haze_strength.unwrap_or(0.22 + 0.48 * cloud).clamp(0.05, 0.95);
    let warmth_bias = tuning.warmth_bias.unwrap_or(0.0).clamp(-0.20, 0.25);
    let sky = evaluate_spectral_sky_dome_and_polarization_zero_heap(eph.sun_dir_enu, [0.0, 0.42, 0.907], turbidity, ozone_du);
    let mut night = BrewsterNocturnalSky {
        surface_ior: 1.333, brewster_rad: 0.0, reflected_dolp: 0.0, polarotaxis_attract: 0.0,
        lunar_phase_rad: eph.lunar_phase_rad, lunar_zenith_rad: eph.lunar_zenith_rad,
        lunar_mag_v: 0.0, opp_surge_factor: 1.0, airglow_557nm_rayl: 250.0, airglow_nir_oh: 800.0,
        zodiacal_flux: 100.0, zenith_sky_mag: 21.9, stokes_q_water: 0.0, stokes_u_water: 0.0,
        night_mode_flag: u32::from(eph.solar_elevation_deg < -6.0), trap_surface_flag: 0,
    };
    eval_brewster_polarization_and_nocturnal_sky(&mut night, 0.927, sky.par_umol_m2_s.max(0.2));
    let (el, is_evening) = (eph.solar_elevation_deg, eph.solar_azimuth_deg > 180.0);
    let is_night = el < -6.0;
    let warm_t = (1.0 - ((el - 1.5) / 28.0)).clamp(0.0, 1.0) as f32;
    let night_t = ((-el - 1.0) / 10.0).clamp(0.0, 1.0) as f32;
    let (id, label, sky_preset, desc) = if is_night {
        ("night", "Night", 3, "Krisciunas-Schaefer moonlit sky with southern airglow and starfield.")
    } else if el < 0.0 {
        ("dusk", "Dusk", 3, "Chappuis ozone civil twilight descending over the catchment.")
    } else if el < 19.0 && !is_evening {
        ("dawn", "Dawn", 2, "Ephemeris low-elevation eastern dawn with Rayleigh/Mie mist scattering.")
    } else if el < 19.0 {
        ("golden-hour", "Golden Hour", 2, "Ephemeris warm ochre-amber late afternoon Rayleigh/Mie scattering.")
    } else {
        ("midday", "Midday", 1, "Ephemeris southern midday 6-band Rayleigh sky dome.")
    };
    // Physically couple all 3 RGB sky channels to 6-band spectral radiance [UV, Blue, Green, Red, NIR, SWIR].
    let s_b = sky.spectral_bands_w_m2_sr;
    let vis_sum = (s_b[1] + s_b[2] + s_b[3]).max(1.0e-5);
    let (spec_r, spec_g, spec_b) = (
        (s_b[3] / vis_sum).clamp(0.05, 0.90),
        (s_b[2] / vis_sum).clamp(0.05, 0.90),
        (s_b[1] / vis_sum).clamp(0.05, 0.90),
    );
    let moon_illum = (1.0 - night.lunar_phase_rad / core::f32::consts::PI).clamp(0.18, 1.0);
    let moon_lift = moon_illum * 0.055;
    let mut r = ((0.18 + 0.56 * warm_t + 0.42 * spec_r + warmth_bias) * (1.0 - 0.30 * haze) + 0.54 * haze * 0.30) * (1.0 - night_t) + (0.030 + moon_lift * 0.55) * night_t;
    let mut g = ((0.44 - 0.10 * warm_t + 0.36 * spec_g) * (1.0 - 0.30 * haze) + 0.57 * haze * 0.30) * (1.0 - night_t) + (0.052 + moon_lift * 0.80) * night_t;
    let mut b = ((0.64 - 0.42 * warm_t + 0.42 * spec_b - warmth_bias * 0.5) * (1.0 - 0.30 * haze) + 0.62 * haze * 0.30) * (1.0 - night_t) + (0.125 + moon_lift * 1.15) * night_t;
    if is_evening && (0.0..19.0).contains(&el) {
        r = (r + 0.14 * warm_t).clamp(0.0, 1.0);
        g = (g - 0.05 * warm_t).clamp(0.05, 1.0);
        b = (b - 0.12 * warm_t).clamp(0.06, 1.0);
    } else if !is_evening && (0.0..19.0).contains(&el) {
        r = (r + 0.05 * warm_t).clamp(0.0, 1.0);
        g = (g + 0.02 * warm_t).clamp(0.05, 1.0);
        b = (b + 0.08 * warm_t).clamp(0.08, 1.0);
    }
    // Night directional light uses true lunar azimuth/elevation (never solar vector clamped to y >= 0.12),
    // with attenuated moonlit ambient fill so trunks/foliage never glow lime-green at night.
    let (dir_vec, light_luma, ambient_fill, default_ev) = if is_night {
        let mut ldir = eph.lunar_dir_enu;
        if ldir[1] < 0.28 {
            // Preserve true lunar azimuth while lifting sky-dome airglow/moonlight scatter above horizon.
            let h_len = ldir[0].hypot(ldir[2]).max(1.0e-4);
            let el_rad = 0.38_f32;
            ldir = [ldir[0] / h_len * el_rad.cos(), el_rad.sin(), ldir[2] / h_len * el_rad.cos()];
        }
        (ldir, 0.16 + 0.08 * moon_illum, 0.055 + 0.025 * moon_illum, -0.55)
    } else {
        let sun_y = eph.sun_dir_enu[1].max(0.06);
        let s_len = (eph.sun_dir_enu[0] * eph.sun_dir_enu[0] + sun_y * sun_y + eph.sun_dir_enu[2] * eph.sun_dir_enu[2]).sqrt().max(1.0e-5);
        let sdir = [eph.sun_dir_enu[0] / s_len, sun_y / s_len, eph.sun_dir_enu[2] / s_len];
        let luma = (1.92 - 0.56 * warm_t) * (1.0 - 0.34 * cloud) * (1.0 - 0.55 * night_t);
        let amb = (0.28 + 0.06 * warm_t) * (1.0 - 0.58 * night_t);
        let ev = (0.10 * warm_t - 0.24 * night_t).clamp(-0.60, 0.40);
        (sdir, luma, amb, ev)
    };
    let exposure_ev = tuning.exposure_ev.unwrap_or(default_ev).clamp(-1.5, 1.5);
    let lighting = if altitude_m.is_finite() && altitude_m >= ORBITAL_STARFIELD_ALTITUDE_M {
        AtmosphereLightingSpec {
            id, label, sky_preset: 0, clear_color: [0.02, 0.03, 0.07, 1.0],
            sun: [0.55, 0.42, 0.72, 1.95, 0.14], exposure_ev: 0.0, starfield_active: true,
            description_en_au: "Orbital starfield atmosphere active above 10 km in OcsFrameTree.",
        }
    } else {
        AtmosphereLightingSpec {
            id, label, sky_preset, clear_color: [r.clamp(0.02, 1.0) as f64, g.clamp(0.03, 1.0) as f64, b.clamp(0.05, 1.0) as f64, 1.0],
            sun: [dir_vec[0], dir_vec[1], dir_vec[2], light_luma, ambient_fill],
            exposure_ev, starfield_active: is_night, description_en_au: desc,
        }
    };
    EphemerisAtmosphereState {
        ephemeris: eph, lighting, spectral_bands_w_m2_sr: s_b, par_umol_m2_s: sky.par_umol_m2_s,
        degree_of_linear_polarization: sky.degree_of_linear_polarization, cloud_cover_01: cloud,
        zenith_sky_mag: night.zenith_sky_mag, r_over_b_ratio: (r / b.max(1.0e-4)).clamp(0.0, 10.0),
    }
}

/// Evaluate 6-band Rayleigh/Mie/Ozone sky + Krisciunas-Schaefer nocturnal sky with default tuning.
pub fn evaluate_ephemeris_atmosphere(
    lat_deg: f64, lon_deg: f64, utc_unix_s: f64, altitude_m: f64, cloud_cover_01: f32,
) -> EphemerisAtmosphereState {
    evaluate_ephemeris_atmosphere_tuned(lat_deg, lon_deg, utc_unix_s, altitude_m, cloud_cover_01, AtmosphereVibeTuning::default())
}

impl TimeOfDayPreset {
    pub const fn all() -> &'static [TimeOfDayPreset] { &[Self::Dawn, Self::Midday, Self::GoldenHour, Self::Dusk] }
    pub const fn as_str(self) -> &'static str {
        match self { Self::Dawn => "dawn", Self::Midday => "midday", Self::GoldenHour => "golden-hour", Self::Dusk => "dusk" }
    }
    pub const fn label(self) -> &'static str {
        match self { Self::Dawn => "Dawn", Self::Midday => "Midday", Self::GoldenHour => "Golden Hour", Self::Dusk => "Dusk" }
    }
    pub const fn reference_utc_s(self) -> f64 {
        match self { Self::Dawn => REF_UTC_DAWN_S, Self::Midday => REF_UTC_MIDDAY_S, Self::GoldenHour => REF_UTC_GOLDEN_HOUR_S, Self::Dusk => REF_UTC_DUSK_S }
    }
    pub fn from_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "dawn" => Some(Self::Dawn), "midday" | "day" | "noon" => Some(Self::Midday),
            "golden-hour" | "golden_hour" | "golden" | "afternoon" => Some(Self::GoldenHour),
            "dusk" | "twilight" | "evening" | "night" => Some(Self::Dusk), _ => None,
        }
    }
    pub fn spec(self) -> AtmosphereLightingSpec {
        let mut s = evaluate_ephemeris_atmosphere(COTTER_DEFAULT_LAT_DEG, COTTER_DEFAULT_LON_DEG, self.reference_utc_s(), 530.0, 0.18).lighting;
        s.id = self.as_str(); s.label = self.label();
        s
    }
}

pub fn resolve_atmosphere_for_altitude(preset: TimeOfDayPreset, altitude_m: f64) -> AtmosphereLightingSpec {
    let mut s = evaluate_ephemeris_atmosphere(COTTER_DEFAULT_LAT_DEG, COTTER_DEFAULT_LON_DEG, preset.reference_utc_s(), altitude_m, 0.18).lighting;
    s.id = preset.as_str(); s.label = preset.label();
    s
}

pub fn format_streaming_status_pill(
    selected_backend: Option<&str>, device_tier: Option<&str>, is_mobile: bool, species_count: usize, ewm_phase: Option<&str>,
) -> String {
    let backend_label = match selected_backend.map(str::trim) {
        Some(b) if b.eq_ignore_ascii_case("webgpu") => "WebGPU",
        Some(b) if b.eq_ignore_ascii_case("webgl2") => "WebGL2",
        Some(b) if !b.is_empty() => b, _ => "Native GPU",
    };
    let tier_norm = device_tier.map(str::trim).map(str::to_ascii_lowercase);
    let tier_label = match tier_norm.as_deref() {
        Some("tier-a") => "Tier A", Some("tier-b") => "Tier B", Some("tier-c") => "Tier C",
        Some(other) if !other.is_empty() => other, _ => "Tier B",
    };
    let mut parts = vec![backend_label.to_string(), tier_label.to_string()];
    if is_mobile { parts.push("Mobile".to_string()); }
    if let Some(phase) = ewm_phase.map(str::trim).filter(|p| !p.is_empty()) { parts.push(phase.to_string()); }
    if species_count > 0 { parts.push(format!("{species_count} species")); }
    parts.join(" · ")
}

#[cfg(test)]
mod ephemeris_tests {
    use super::*;
    use crate::runtime::plenum_world::{BitemporalEarthClock, ScenarioBranch};

    #[test]
    fn solar_ephemeris_chromaticity_dawn_midday_golden_night_at_cotter() {
        let dawn = evaluate_ephemeris_atmosphere(COTTER_DEFAULT_LAT_DEG, COTTER_DEFAULT_LON_DEG, REF_UTC_DAWN_S, 530.0, 0.15);
        let midday = evaluate_ephemeris_atmosphere(COTTER_DEFAULT_LAT_DEG, COTTER_DEFAULT_LON_DEG, REF_UTC_MIDDAY_S, 530.0, 0.15);
        let golden = evaluate_ephemeris_atmosphere(COTTER_DEFAULT_LAT_DEG, COTTER_DEFAULT_LON_DEG, REF_UTC_GOLDEN_HOUR_S, 530.0, 0.15);
        let night = evaluate_ephemeris_atmosphere(COTTER_DEFAULT_LAT_DEG, COTTER_DEFAULT_LON_DEG, REF_UTC_NIGHT_S, 530.0, 0.15);
        assert!(midday.ephemeris.solar_elevation_deg > 50.0);
        assert!(dawn.ephemeris.solar_elevation_deg > 0.0 && dawn.ephemeris.solar_elevation_deg < 20.0);
        assert!(golden.ephemeris.solar_elevation_deg > 0.0 && golden.ephemeris.solar_elevation_deg < 15.0);
        assert!(night.ephemeris.solar_elevation_deg < -25.0);
        assert!(golden.r_over_b_ratio > midday.r_over_b_ratio * 1.4);
        // Verify all 3 RGB channels genuinely vary (no constant-green lerp regression).
        assert!((midday.lighting.clear_color[1] - golden.lighting.clear_color[1]).abs() > 0.03);
        assert!((dawn.lighting.clear_color[1] - midday.lighting.clear_color[1]).abs() > 0.01);
        // Night uses lunar azimuth, enables starfield, and attenuates ambient fill.
        assert!(night.lighting.starfield_active);
        assert!(night.lighting.sun[4] <= 0.10);
        let l_az = night.ephemeris.lunar_dir_enu[0].atan2(night.ephemeris.lunar_dir_enu[2]);
        let d_az = night.lighting.sun[0].atan2(night.lighting.sun[2]);
        assert!((l_az - d_az).abs() < 1e-3, "night light must follow real lunar azimuth");
        assert!(night.lighting.clear_color[2] > 0.08 && night.lighting.clear_color[2] < 0.30);
    }

    #[test]
    fn bitemporal_strata_clock_coherence_and_time_of_day_vibe_eval() {
        let strata = BitemporalStrataClock::from_earth_clock(BitemporalEarthClock::new(2032.0, 1_792_031_400, ScenarioBranch::StormFloodRegime));
        assert!(strata.is_coherent() && strata.branch_q == 3 && strata.stratum1_fluvial_climate_factor > 1.2);
        let omeo_1834 = BitemporalStrataClock::from_earth_clock(BitemporalEarthClock::new(1834.0, 1_792_031_400, ScenarioBranch::EmpiricalBaseline));
        assert!(omeo_1834.is_coherent() && omeo_1834.stratum3_earthworks_mode03_weight_01 == 0.0);
        #[cfg(feature = "qualia-runtime")]
        {
            let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
            let src = std::fs::read_to_string(root.join("site/world/time-of-day.vibe"))
                .expect("read site/world/time-of-day.vibe");
            let mut host = qualia_core_db::vibe_host::PoetSnapshot::default();
            let mv = crate::policy::evaluate(&mut host, &src, "ephemeris_atmosphere",
                &[serde_json::json!(COTTER_DEFAULT_LAT_DEG), serde_json::json!(COTTER_DEFAULT_LON_DEG), serde_json::json!(REF_UTC_MIDDAY_S), serde_json::json!(0.18)]).unwrap();
            assert!(mv["sun_elevation_deg"].as_f64().unwrap() > 50.0);
            assert!(mv["turbidity"].as_f64().unwrap() > 1.0);
            let sv = crate::policy::evaluate(&mut host, &src, "bitemporal_strata_policy",
                &[serde_json::json!(strata.valid_time_tai_s as f64), serde_json::json!(strata.tx_time_s as f64), serde_json::json!(strata.branch_q as f64)]).unwrap();
            assert_eq!(sv["coherent"].as_bool(), Some(true));
        }
    }
}
