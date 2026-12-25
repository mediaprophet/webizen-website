//! Water geometry admission and hydrology/optics configuration for `QualiaPortal`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

pub(super) fn apply_scene_water(
    portal: &mut QualiaPortal,
    water: &Water,
    settings: &Value,
) -> Result<bool, JsValue> {
    if let Some(ref hyd) = water.hydrology {
        portal.set_water_regime_named(&hyd.regime, hyd.flow_angle_rad)?;
        portal.set_water_profile(&hyd.profile)?;
        portal.set_water_surface(
            hyd.colour_rgba[0],
            hyd.colour_rgba[1],
            hyd.colour_rgba[2],
            hyd.colour_rgba[3],
            hyd.wave_amplitude,
            hyd.wave_frequency,
            hyd.quality_tier,
        );
        portal.set_water_emf_band(
            hyd.emf_band_id,
            hyd.stokes_polarizer_gain,
            hyd.stokes_analyzer_angle_rad,
        )?;
        portal.set_water_weather(
            hyd.weather[0],
            hyd.weather[1],
            hyd.weather[2],
            hyd.weather[3],
        )?;
        let calm_cascade = if hyd.regime == "river" && hyd.cascade[0] <= 1.25 {
            0.0_f32
        } else {
            hyd.cascade[0]
        };
        portal.set_water_cascade(calm_cascade, hyd.cascade[1], hyd.cascade[2])?;
        if !hyd.optics_emf_raw.is_empty() {
            portal.set_water_emf_envelope(&hyd.optics_emf_raw)?;
        }
        if !hyd.obstacles_packed.is_empty() {
            portal.set_water_obstacles_packed(&hyd.obstacles_packed)?;
        }
    }
    let (mut min_z, mut max_z) = (f32::INFINITY, f32::NEG_INFINITY);
    for v in water.positions.chunks_exact(3) {
        if v[2].is_finite() {
            min_z = min_z.min(v[2]);
            max_z = max_z.max(v[2]);
        }
    }
    let z_span = if max_z >= min_z { max_z - min_z } else { 0.0 };
    let admitted = if z_span >= 500.0 {
        portal.set_water_geometry(&water.positions, &water.indices)?
    } else {
        let mut summer_positions = water.positions.clone();
        for v in summer_positions.chunks_exact_mut(3) {
            v[1] -= 0.34_f32;
        }
        let mut summer_indices = Vec::with_capacity(water.indices.len());
        for tri in water.indices.chunks_exact(3) {
            let mut inside_campsite_or_bank = false;
            let mut cx = 0.0_f64;
            let mut cz = 0.0_f64;
            let mut count = 0.0_f64;
            for &idx in tri {
                let base = (idx as usize) * 3;
                if base + 2 < summer_positions.len() {
                    let x = summer_positions[base] as f64;
                    let z = summer_positions[base + 2] as f64;
                    cx += x;
                    cz += z;
                    count += 1.0;
                    let d_camp = (x + 20.5).hypot(z - 28.5);
                    let river_dist = (x - locomotion::catchment_river_x(z)).abs();
                    if d_camp < 22.0 || river_dist > 8.5 {
                        inside_campsite_or_bank = true;
                        break;
                    }
                }
            }
            if !inside_campsite_or_bank && count > 0.5 {
                cx /= count;
                cz /= count;
                if (cx + 20.5).hypot(cz - 28.5) < 22.0
                    || (cx - locomotion::catchment_river_x(cz)).abs() > 8.5
                {
                    inside_campsite_or_bank = true;
                }
            }
            if !inside_campsite_or_bank {
                summer_indices.extend_from_slice(tri);
            }
        }
        portal.set_water_geometry(&summer_positions, &summer_indices)?
    };
    if admitted && water.hydrology.is_none() {
        let cfg = &settings["water"];
        let _rgba: [f32; 4] = serde_json::from_value(cfg["colour"].clone()).map_err(err)?;
        portal.set_water_regime_named("river", Some(1.111))?;
        portal.set_water_profile("eucalyptus_blackwater")?;
        portal.set_water_surface(
            0.11_f32,
            0.16_f32,
            0.09_f32,
            0.66_f32,
            cfg["amplitude"].as_f64().unwrap_or(0.025).max(0.048) as f32,
            cfg["frequency"].as_f64().unwrap_or(1.0).max(2.15) as f32,
            cfg["quality"].as_u64().unwrap_or(1).max(2) as u32,
        );
    }
    Ok(admitted)
}

pub(super) fn set_space_water_hidden(w: &mut World, hide: bool) -> Result<(), JsValue> {
    if hide {
        if !w.water_hidden_for_space {
            w.portal.set_water_wakes_packed(&[])?;
            w.portal.set_water_geometry(&[], &[])?;
            w.water_hidden_for_space = true;
        }
    } else if w.water_hidden_for_space {
        if let Some(water) = w.scene.water.clone() {
            let settings = w.receipt["presentation_settings"].clone();
            apply_scene_water(&mut w.portal, &water, &settings)?;
        }
        w.water_hidden_for_space = false;
    }
    Ok(())
}
