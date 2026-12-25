//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::geometry::{quat_yaw_pitch_roll, yaw_axes_xz};
use super::types::{ISO_SKID_BAY_COUNT, ISO_SKID_BAY_PITCH_M};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// ISO-Skid 6-Bay Rack & BayBus Thermal Solver
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BayModuleInput {
    pub id: String,
    pub bay_index: u32,
    pub bay_span: u32,
    pub thermal_export_kw: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeatedBayModule {
    pub id: String,
    pub bay_index: u32,
    pub bay_span: u32,
    pub local_bay_offset_m: f64,
    pub world_translation: [f64; 3],
    pub world_rotation: [f64; 4],
    pub thermal_export_kw: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkidRackAssembly {
    pub rack_id: String,
    pub seated_modules: Vec<SeatedBayModule>,
    pub occupied_bays: [bool; 6],
    pub net_thermal_export_kw: f64,
    pub exported_heat_kw: f64,
    pub imported_heat_kw: f64,
    pub bay_bus_coupled: bool,
}

/// Compute local bay center offset along the 6-bay ISO-20ft rack axis (`0.90 m` pitch):
/// `z_bay = -2.25 + (bay_index as f64 + 0.5 * bay_span as f64 - 0.5) * 0.90`.
pub fn iso_skid_bay_offset_m(bay_index: u32, bay_span: u32) -> Result<f64, String> {
    if !(1..=2).contains(&bay_span) {
        return Err("bay_span_exceeds_two".to_string());
    }
    if bay_index + bay_span > ISO_SKID_BAY_COUNT {
        return Err(format!(
            "Bay allocation [{}, {}) exceeds 6-bay iso_skid_20 rack",
            bay_index,
            bay_index + bay_span
        ));
    }
    Ok(-2.25 + (bay_index as f64 + 0.5 * bay_span as f64 - 0.5) * ISO_SKID_BAY_PITCH_M)
}

/// Seat `SkidBay` modules into a parent `skid-iso-20` rack and compute rack-level net `thermal_export_kw`.
pub fn solve_skid_rack_bay_bus(
    rack_id: &str,
    rack_translation: [f64; 3],
    rack_yaw_rad: f64,
    modules: &[BayModuleInput],
) -> Result<SkidRackAssembly, String> {
    let mut occupied = [false; 6];
    let mut seated = Vec::with_capacity(modules.len());
    let (axis_x, _) = yaw_axes_xz(rack_yaw_rad);
    let rot = quat_yaw_pitch_roll(rack_yaw_rad, 0.0, 0.0);

    let mut net_kw = 0.0;
    let mut exported_kw = 0.0;
    let mut imported_kw = 0.0;

    for m in modules {
        let offset_m = iso_skid_bay_offset_m(m.bay_index, m.bay_span)?;
        for slot in m.bay_index..(m.bay_index + m.bay_span) {
            if occupied[slot as usize] {
                return Err(format!("ISO-skid bay {slot} already occupied"));
            }
            occupied[slot as usize] = true;
        }
        let world_translation = [
            rack_translation[0] + axis_x[0] * offset_m,
            rack_translation[1] + 0.23,
            rack_translation[2] + axis_x[1] * offset_m,
        ];
        if m.thermal_export_kw.is_finite() {
            net_kw += m.thermal_export_kw;
            if m.thermal_export_kw >= 0.0 {
                exported_kw += m.thermal_export_kw;
            } else {
                imported_kw += -m.thermal_export_kw;
            }
        }
        seated.push(SeatedBayModule {
            id: m.id.clone(),
            bay_index: m.bay_index,
            bay_span: m.bay_span,
            local_bay_offset_m: offset_m,
            world_translation,
            world_rotation: rot,
            thermal_export_kw: m.thermal_export_kw,
        });
    }

    Ok(SkidRackAssembly {
        rack_id: rack_id.to_string(),
        seated_modules: seated,
        occupied_bays: occupied,
        net_thermal_export_kw: net_kw,
        exported_heat_kw: exported_kw,
        imported_heat_kw: imported_kw,
        bay_bus_coupled: modules.len() >= 2,
    })
}
