// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Water refraction parameters, CDOM blackwater absorption, Brewster polarization,
//! and 6-band `.emf` complex permittivity (`eps_r + i*eps_i`) coupled to `QualiaPortal`.

use biosphere_authoring_forge::{
    BrewsterNocturnalSky, UnderwaterBioOpticsCell, eval_brewster_polarization_and_nocturnal_sky,
    eval_underwater_cdom_and_snell_window,
};
use serde::{Deserialize, Serialize};

/// Reference 6 spectral bands in nanometres: `[UV, Blue, Green, Red, NIR, SWIR]`.
pub const WATER_EMF_WAVELENGTHS_NM: [f32; 6] = [360.0, 450.0, 550.0, 650.0, 850.0, 1600.0];

/// Chromatic refractive index `n(lambda)` of freshwater across the 6 `.emf` bands.
const WATER_IOR_6BAND: [f32; 6] = [1.3475, 1.3390, 1.3340, 1.3314, 1.3282, 1.3180];

/// Bio-geo-optical constituent preset for a DEM catchment reach.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WaterOpticsProfile {
    pub profile_name: &'static str,
    pub cdom_a412_m_inv: f32,
    pub cdom_slope_nm_inv: f32,
    pub chlorophyll_mg_m3: f32,
    pub turbidity_ntu: f32,
    pub water_temp_c: f32,
    pub salinity_psu: f32,
    pub thin_film_nm: f32,
    pub shore_blend_width_m: f32,
}

impl WaterOpticsProfile {
    /// Eucalyptus tannin blackwater typical of the Cotter / Murrumbidgee riparian reach.
    pub const fn eucalyptus_blackwater() -> Self {
        Self {
            profile_name: "eucalyptus_blackwater",
            cdom_a412_m_inv: 1.65,
            cdom_slope_nm_inv: 0.0156,
            chlorophyll_mg_m3: 1.4,
            turbidity_ntu: 2.2,
            water_temp_c: 13.5,
            salinity_psu: 0.08,
            thin_film_nm: 120.0,
            shore_blend_width_m: 1.6,
        }
    }

    /// Clear cold alpine snowmelt stream (Talbingo / Kosciuszko / Omeo high country).
    pub const fn alpine_snowmelt() -> Self {
        Self {
            profile_name: "intact_armored_stream",
            cdom_a412_m_inv: 0.28,
            cdom_slope_nm_inv: 0.0170,
            chlorophyll_mg_m3: 0.5,
            turbidity_ntu: 0.8,
            water_temp_c: 6.5,
            salinity_psu: 0.02,
            thin_film_nm: 0.0,
            shore_blend_width_m: 1.2,
        }
    }
}

/// Physically derived water refraction, shoreline transparency, and `.emf` complex permittivity.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct WaterOpticalEnvelope {
    pub profile: WaterOpticsProfile,
    pub water_depth_m: f32,
    pub refraction_ior_4band: [f32; 4],
    pub snell_crit_rad_4band: [f32; 4],
    pub band_abs_m_inv_6band: [f32; 6],
    /// Complex relative permittivity `(eps_real, eps_imag)` per band from `(n + i*k)^2`.
    pub complex_permittivity_re_im: [[f32; 2]; 6],
    pub brewster_rad: f32,
    pub reflected_dolp_at_brewster: f32,
    pub fresnel_f0: f32,
    /// Translucent linear RGBA preview guaranteed strictly `< 0.88` alpha (zero opaque polygon water).
    pub surface_rgba: [f32; 4],
    pub wave_amplitude_m: f32,
    pub wave_frequency_hz: f32,
}

/// Compute 6-band complex relative permittivity `eps = (n + i*k)^2` from spectral absorption `a(lambda)`.
pub fn water_complex_permittivity_6band(
    band_abs_m_inv: [f32; 6],
    salinity_psu: f32,
) -> [[f32; 2]; 6] {
    let sal_boost = 1.0 + salinity_psu.clamp(0.0, 45.0) * 0.00055;
    let mut out = [[0.0f32; 2]; 6];
    let four_pi = 4.0 * core::f32::consts::PI;
    for i in 0..6 {
        let n = WATER_IOR_6BAND[i] * sal_boost;
        let lambda_m = WATER_EMF_WAVELENGTHS_NM[i] * 1.0e-9;
        // Extinction coefficient k = a * lambda / (4 * pi), floored to avoid zero-loss degeneracy.
        let k = (band_abs_m_inv[i].max(1.0e-4) * lambda_m / four_pi).max(1.0e-9);
        out[i] = [n * n - k * k, 2.0 * n * k];
    }
    out
}

/// Evaluate complete refraction, Beer–Lambert CDOM transmittance, Brewster polarization,
/// and 6-band `.emf` complex permittivity for a water reach.
pub fn evaluate_water_optical_envelope(
    profile: WaterOpticsProfile,
    mean_depth_m: f32,
    incidence_angle_rad: f32,
    mean_flow_speed_m_s: f32,
) -> WaterOpticalEnvelope {
    let depth = mean_depth_m.max(0.05);
    let mut bio = UnderwaterBioOpticsCell {
        cdom_a412_m_inv: profile.cdom_a412_m_inv,
        cdom_slope_nm_inv: profile.cdom_slope_nm_inv,
        chl_water_mg_m3: profile.chlorophyll_mg_m3,
        turbidity_ntu: profile.turbidity_ntu,
        water_depth_m: depth,
        band_abs_m_inv: [0.0; 6],
        snell_crit_rad: [0.0; 4],
        cell_xy_idx: 0,
    };
    eval_underwater_cdom_and_snell_window(&mut bio);

    let complex_eps = water_complex_permittivity_6band(bio.band_abs_m_inv, profile.salinity_psu);
    let mut brewster = BrewsterNocturnalSky {
        surface_ior: WATER_IOR_6BAND[2],
        brewster_rad: 0.0,
        reflected_dolp: 0.0,
        polarotaxis_attract: 0.0,
        lunar_phase_rad: 0.6,
        lunar_zenith_rad: 0.7,
        lunar_mag_v: 0.0,
        opp_surge_factor: 1.0,
        airglow_557nm_rayl: 250.0,
        airglow_nir_oh: 800.0,
        zodiacal_flux: 100.0,
        zenith_sky_mag: 21.8,
        stokes_q_water: 0.0,
        stokes_u_water: 0.0,
        night_mode_flag: 0,
        trap_surface_flag: 0,
    };
    let inc = if incidence_angle_rad.is_finite() {
        incidence_angle_rad.clamp(0.05, 1.50)
    } else {
        WATER_IOR_6BAND[2].atan()
    };
    eval_brewster_polarization_and_nocturnal_sky(&mut brewster, inc, 120.0);

    // Beer-Lambert optical thickness -> translucent RGB tint and alpha (< 0.88 strictly).
    let optical_path = depth.clamp(0.15, 4.0);
    let trans_r = (-bio.band_abs_m_inv[3] * optical_path * 0.45).exp();
    let trans_g = (-bio.band_abs_m_inv[2] * optical_path * 0.50).exp();
    let trans_b = (-bio.band_abs_m_inv[1] * optical_path * 0.60).exp();
    let r = (0.04 + 0.16 * trans_r).clamp(0.04, 0.30);
    let g = (0.09 + 0.22 * trans_g).clamp(0.08, 0.36);
    let b = (0.08 + 0.24 * trans_b).clamp(0.06, 0.38);
    let alpha = (0.44 + 0.30 * (1.0 - (-optical_path * 0.65).exp())).clamp(0.42, 0.78);

    let n_vis = WATER_IOR_6BAND[2];
    let fresnel_f0 = ((n_vis - 1.0) / (n_vis + 1.0)).powi(2);
    let speed = mean_flow_speed_m_s.max(0.0).clamp(0.0, 5.0);
    let wave_amplitude_m = (0.032 + 0.018 * speed).clamp(0.030, 0.120);
    let wave_frequency_hz = (1.65 + 0.65 * speed).clamp(1.60, 4.50);

    WaterOpticalEnvelope {
        profile,
        water_depth_m: depth,
        refraction_ior_4band: [
            WATER_IOR_6BAND[0],
            WATER_IOR_6BAND[1],
            WATER_IOR_6BAND[2],
            WATER_IOR_6BAND[3],
        ],
        snell_crit_rad_4band: bio.snell_crit_rad,
        band_abs_m_inv_6band: bio.band_abs_m_inv,
        complex_permittivity_re_im: complex_eps,
        brewster_rad: brewster.brewster_rad,
        reflected_dolp_at_brewster: brewster.reflected_dolp,
        fresnel_f0,
        surface_rgba: [r, g, b, alpha],
        wave_amplitude_m,
        wave_frequency_hz,
    }
}

/// Bind DEM-derived water refraction, CDOM constituents, complex-permittivity EMF band,
/// and translucent surface optics into `QualiaPortal` (never opaque flat polygon water).
#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub fn apply_dem_water_optics_to_portal(
    portal: &mut qualia_core_db::QualiaPortal,
    env: &WaterOpticalEnvelope,
    regime_name: &str,
    flow_angle_rad: f32,
    quality_tier: u32,
) -> Result<(), wasm_bindgen::JsValue> {
    portal.set_water_regime_named(regime_name, Some(flow_angle_rad))?;
    portal.set_water_profile(env.profile.profile_name)?;
    portal.set_water_constituents(
        env.profile.cdom_a412_m_inv,
        env.profile.turbidity_ntu,
        env.profile.chlorophyll_mg_m3,
        0.08,
        env.profile.water_temp_c,
        env.profile.salinity_psu,
        env.profile.thin_film_nm,
    )?;
    portal.set_water_surface(
        env.surface_rgba[0],
        env.surface_rgba[1],
        env.surface_rgba[2],
        env.surface_rgba[3].min(0.84),
        env.wave_amplitude_m,
        env.wave_frequency_hz,
        quality_tier.max(2),
    );
    portal.set_water_emf_band(0, env.reflected_dolp_at_brewster.clamp(0.0, 1.0), env.brewster_rad)?;
    Ok(())
}
