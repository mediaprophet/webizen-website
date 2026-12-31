// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Riparian water wakes and locomotion telemetry receipt sync.
//! Note: Explorer 13/13 IK joint writing is exclusively owned by `play/character_placement.rs`
//! (`w4-sota10`, single IK writer per Wave 4 `MAJOR #5`).

use serde_json::json;
use wasm_bindgen::JsValue;

use super::super::ocs_frames::ScaleRegime;
use super::state::ENGINE;
use super::terrain::catchment_river_x;
use super::types::{MovementMode, CATCHMENT_WATER_LEVEL_M};

pub(super) fn update_riparian_water_wakes(w: &mut super::super::World) -> Result<(), JsValue> {
    if w.water_hidden_for_space || w.reduced || w.scene.water.is_none() {
        return Ok(());
    }
    let t_s = (w.last_frame * 0.001) as f64;
    let mut wakes = Vec::with_capacity(6 * 8);

    let live_aquatic_count = super::super::play::append_live_water_wakes(t_s, &mut wakes);
    if live_aquatic_count == 0 {
        let duck_phase = t_s * 0.14;
        let duck_z = 16.5 + 7.5 * duck_phase.sin();
        let duck_vz = 7.5 * 0.14 * duck_phase.cos();
        let duck_x = catchment_river_x(duck_z) + 2.2 * (duck_phase * 1.7).cos();
        let duck_vx = (catchment_river_x(duck_z + 0.5) - catchment_river_x(duck_z - 0.5)) * duck_vz
            - 2.2 * 1.7 * 0.14 * (duck_phase * 1.7).sin();
        wakes.extend_from_slice(&[
            duck_x as f32,
            duck_z as f32,
            t_s as f32,
            0.38_f32,
            duck_vx as f32,
            duck_vz as f32,
            0.022_f32,
            1.0_f32,
        ]);

        let plat_phase = t_s * 0.19 + 1.4;
        let plat_z = -7.0 + 5.8 * plat_phase.cos();
        let plat_vz = -5.8 * 0.19 * plat_phase.sin();
        let plat_x = catchment_river_x(plat_z) - 1.6 * (plat_phase * 1.3).sin();
        let plat_vx = (catchment_river_x(plat_z + 0.5) - catchment_river_x(plat_z - 0.5)) * plat_vz
            - 1.6 * 1.3 * 0.19 * (plat_phase * 1.3).cos();
        wakes.extend_from_slice(&[
            plat_x as f32,
            plat_z as f32,
            t_s as f32,
            0.32_f32,
            plat_vx as f32,
            plat_vz as f32,
            0.018_f32,
            1.0_f32,
        ]);
    }

    ENGINE.with(|e| {
        let Ok(core) = e.try_borrow() else {
            return;
        };
        if core.regime == ScaleRegime::LocalEnu {
            let (px, pz) = (core.pos[0], core.pos[2]);
            let river_dist = (px - catchment_river_x(pz)).abs();
            let ground_y = core.ground_y();
            if river_dist < 8.2 && ground_y <= CATCHMENT_WATER_LEVEL_M + 0.12 {
                let speed = core.last_speed_mps;
                if speed > 0.08 {
                    let vx = core.last_move_dir[0] * speed;
                    let vz = core.last_move_dir[1] * speed;
                    let hull_r = if core.mode == MovementMode::DriveVehicle {
                        1.35_f32
                    } else {
                        0.46_f32
                    };
                    let amp = ((speed * 0.016).clamp(0.018, 0.075)) as f32;
                    wakes.extend_from_slice(&[
                        px as f32,
                        pz as f32,
                        t_s as f32,
                        hull_r,
                        vx as f32,
                        vz as f32,
                        amp,
                        1.0_f32,
                    ]);
                }
            }
        }
    });

    w.portal.set_water_wakes_packed(&wakes)?;
    Ok(())
}

pub(super) fn sync_locomotion_receipt(w: &mut super::super::World) {
    ENGINE.with(|e| {
        let Ok(core) = e.try_borrow() else {
            return;
        };
        let ground = core.ground_y();
        let alt = core.altitude_m();
        let mode_str = if super::super::play::is_vehicle_active() {
            "drive"
        } else {
            core.mode.as_str()
        };
        w.receipt["movement_mode"] = json!(mode_str);
        w.receipt["rhizosphere_xray"] = json!(core.rhizosphere_xray);
        w.receipt["anatomy_xray"] = json!(core.anatomy_xray);
        w.receipt["camera_perspective"] = json!(core.perspective_str());
        w.receipt["ocs_regime"] = json!(core.regime.as_str());
        w.receipt["locomotion"] = json!({
            "mode": mode_str,
            "altitude_m": alt,
            "ground_y_m": ground,
            "wading": core.is_wading(),
            "water_depth_m": core.water_depth_m,
            "slope_deg": core.last_slope_deg,
            "fixed_hz": 64.0,
            "last_substeps": core.last_substeps,
            "ocs_regime": core.regime.as_str(),
            "pos": [core.pos[0], core.eye_y, core.pos[2]],
            "rhizosphere_xray": core.rhizosphere_xray,
            "anatomy_xray": core.anatomy_xray,
            "camera_perspective": core.perspective_str()
        });
    });
}
