//! Dynamic scene light synchronization and EWM state loop entry point.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

/// Retired standalone RAF registration (`LOOP-01` / `WP-27`): EWM, vehicle physics, and wildlife
/// now run deterministically inside the single `runtime::frame` 60 Hz scheduler via
/// [`tick_ewm_and_vehicles`].
pub(super) fn start_ewm_state_loop(_state: &Shared) -> Result<(), JsValue> {
    Ok(())
}

pub(super) fn sync_dynamic_scene_lights(w: &mut World, rig: &VehicleRig, vehicle_active: bool) {
    let tod = super::super::instruments::species::current_time_of_day();
    let env_scale: f32 = match tod {
        super::super::instruments::species::TimeOfDayPreset::Dusk => 1.0,
        super::super::instruments::species::TimeOfDayPreset::GoldenHour
        | super::super::instruments::species::TimeOfDayPreset::Dawn => 0.45,
        super::super::instruments::species::TimeOfDayPreset::Midday => 0.0,
    };
    let camp_on = rig.camp_deployed && !rig.trailer.hitch_attached;
    let lights_needed = env_scale > 0.0 || vehicle_active || camp_on;
    let sig = if !lights_needed {
        0u64
    } else {
        let qx = ((rig.x * 20.0).round() as i64) as u64;
        let qz = ((rig.z * 20.0).round() as i64) as u64;
        let qyaw = ((rig.yaw * 100.0).round() as i64) as u64;
        let tod_bits = (env_scale * 100.0).round() as u64;
        qx.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ qz.rotate_left(17)
            ^ qyaw.rotate_left(33)
            ^ (tod_bits << 48)
            ^ (u64::from(vehicle_active) << 58)
            ^ (u64::from(camp_on) << 59)
    };
    let unchanged = LAST_SCENE_LIGHTS_SIG.with(|c| {
        if c.get() == sig {
            true
        } else {
            c.set(sig);
            false
        }
    });
    if unchanged {
        return;
    }
    if !lights_needed {
        w.portal.clear_scene_lights();
        return;
    }

    let mut packed: Vec<f32> = Vec::with_capacity(12 * 8);
    let mut push_light =
        |pos: [f32; 3], range: f32, color: [f32; 3], intensity: f32, dir: [f32; 3], cone: f32| {
            packed.extend_from_slice(&[
                pos[0], pos[1], pos[2], range, color[0], color[1], color[2], intensity, dir[0],
                dir[1], dir[2], cone,
            ]);
        };

    if vehicle_active || env_scale > 0.0 {
        let fwd_x = (-rig.yaw.sin()) as f32;
        let fwd_z = (-rig.yaw.cos()) as f32;
        let right_x = rig.yaw.cos() as f32;
        let right_z = (-rig.yaw.sin()) as f32;
        let base_y = (rig.y as f32) + 0.78;
        let head_int = if vehicle_active {
            4.2
        } else {
            2.2 * env_scale.max(0.25)
        };
        let aim = [fwd_x * 0.99, -0.14, fwd_z * 0.99];
        for side in [-0.72_f32, 0.72_f32] {
            let hx = (rig.x as f32) + fwd_x * 2.15 + right_x * side;
            let hz = (rig.z as f32) + fwd_z * 2.15 + right_z * side;
            push_light([hx, base_y, hz], 34.0, [1.0, 0.96, 0.88], head_int, aim, 0.78);
        }
        let tail_x = (rig.x as f32) - fwd_x * 2.15;
        let tail_z = (rig.z as f32) - fwd_z * 2.15;
        let tail_int = if vehicle_active { 1.15 } else { 0.65 * env_scale };
        if tail_int > 0.05 {
            push_light(
                [tail_x, base_y + 0.08, tail_z],
                6.0,
                [1.0, 0.14, 0.08],
                tail_int,
                [0.0, -1.0, 0.0],
                0.0,
            );
        }
    }

    if camp_on || env_scale > 0.0 {
        let cx = rig.trailer.x as f32;
        let cz = rig.trailer.z as f32;
        let cy = (rig.trailer.y as f32) + 1.65;
        let camp_int = if camp_on { 2.3 } else { 1.45 * env_scale };
        push_light([cx, cy, cz], 11.5, [1.0, 0.76, 0.44], camp_int, [0.0, -1.0, 0.0], 0.0);
    }

    if env_scale > 0.0 {
        let camp_gy = super::super::locomotion::catchment_height_at(-16.5, 22.0) as f32;
        push_light(
            [-16.5, camp_gy + 1.35, 22.0],
            12.0,
            [1.0, 0.72, 0.38],
            1.9 * env_scale,
            [0.0, -1.0, 0.0],
            0.0,
        );
        for (px, pz) in [(44.0_f64, 138.0_f64), (52.0, 152.0), (60.0, 144.0)] {
            let gy = super::super::locomotion::catchment_height_at(px, pz) as f32;
            push_light(
                [px as f32, gy + 3.4, pz as f32],
                18.0,
                [1.0, 0.78, 0.46],
                2.2 * env_scale,
                [0.0, -1.0, 0.0],
                0.0,
            );
        }
    }

    w.portal.set_scene_lights_packed(&packed);
}
