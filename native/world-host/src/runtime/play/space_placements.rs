//! Space taxi, EVA pilot, and booster plume flight placement updates.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn space_taxi_flight_rotation(
    core_yaw: f32,
    core_pitch: f32,
    keys_up: bool,
    keys_down: bool,
) -> [f64; 4] {
    let rot_y = core_yaw as f64 + std::f64::consts::PI;
    let key_climb = if keys_up { 0.24 } else { 0.0 } - if keys_down { 0.24 } else { 0.0 };
    let look_climb = -(core_pitch as f64 - super::super::space_taxi::CHASE_PITCH as f64);
    let pitch_x = -(look_climb * 0.45 + key_climb).clamp(-0.38, 0.38);
    quat_yaw_pitch_roll(rot_y, pitch_x, 0.0)
}

pub(super) fn apply_space_taxi_placement(
    w: &mut World,
    in_local_enu: bool,
    boarded: bool,
    third_person: bool,
    core_pos: [f64; 3],
    core_yaw: f32,
    core_pitch: f32,
    keys_up: bool,
    keys_down: bool,
) -> bool {
    let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == super::super::space_taxi::PLAYABLE_SLUG)
    else {
        return false;
    };
    let (translation, rotation, scale) = if !in_local_enu {
        if third_person {
            (
                [0.0, -0.50, 0.0],
                space_taxi_flight_rotation(core_yaw, core_pitch, keys_up, keys_down),
                [1.0, 1.0, 1.0],
            )
        } else {
            (
                [0.0, -500.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            )
        }
    } else if boarded {
        if third_person {
            (
                [core_pos[0], core_pos[1] - 0.55, core_pos[2]],
                space_taxi_flight_rotation(core_yaw, core_pitch, keys_up, keys_down),
                [1.0, 1.0, 1.0],
            )
        } else {
            (
                [core_pos[0], core_pos[1] - 500.0, core_pos[2]],
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            )
        }
    } else {
        (
            [
                super::super::space_taxi::TAXI_PARK_X,
                super::super::space_taxi::taxi_park_y(),
                super::super::space_taxi::TAXI_PARK_Z,
            ],
            [0.0, -0.7071067811865476, 0.0, 0.7071067811865476],
            [1.0, 1.0, 1.0],
        )
    };
    upsert_single_placement(asset, super::super::space_taxi::PLAYABLE_SLUG, translation, rotation, scale)
}

pub(super) fn apply_eva_pilot_placement(
    w: &mut World,
    in_local_enu: bool,
    boarded: bool,
    third_person: bool,
    core_pos: [f64; 3],
    core_yaw: f32,
    core_pitch: f32,
    keys_up: bool,
    keys_down: bool,
) -> bool {
    let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == super::super::space_taxi::EVA_PILOT_SLUG)
    else {
        return false;
    };
    let (translation, rotation, scale) = if !in_local_enu {
        if third_person {
            (
                [0.0, -0.50, 0.0],
                space_taxi_flight_rotation(core_yaw, core_pitch, keys_up, keys_down),
                [1.0, 1.0, 1.0],
            )
        } else {
            (
                [0.0, -500.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            )
        }
    } else if boarded && third_person {
        (
            [core_pos[0], core_pos[1] - 0.55, core_pos[2]],
            space_taxi_flight_rotation(core_yaw, core_pitch, keys_up, keys_down),
            [1.0, 1.0, 1.0],
        )
    } else {
        (
            [core_pos[0], core_pos[1] - 500.0, core_pos[2]],
            [0.0, 0.0, 0.0, 1.0],
            [0.01, 0.01, 0.01],
        )
    };
    upsert_single_placement(asset, super::super::space_taxi::EVA_PILOT_SLUG, translation, rotation, scale)
}

pub(super) fn apply_booster_plume_placement(
    w: &mut World,
    in_local_enu: bool,
    boarded: bool,
    third_person: bool,
    core_pos: [f64; 3],
    core_yaw: f32,
    core_pitch: f32,
    keys_fwd: bool,
    keys_back: bool,
    keys_up: bool,
    keys_down: bool,
    keys_sprint: bool,
    space_clock_s: f64,
) -> bool {
    let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == super::super::space_taxi::BOOSTER_PLUME_SLUG)
    else {
        return false;
    };
    let stow_pos = if in_local_enu {
        [core_pos[0], core_pos[1] - 500.0, core_pos[2]]
    } else {
        [0.0, -500.0, 0.0]
    };
    let Some(scale) = super::super::space_taxi::booster_plume_scale(
        boarded,
        third_person,
        keys_fwd,
        keys_back,
        keys_up,
        keys_down,
        keys_sprint,
        space_clock_s,
    ) else {
        return upsert_single_placement(
            asset,
            super::super::space_taxi::BOOSTER_PLUME_SLUG,
            stow_pos,
            [0.0, 0.0, 0.0, 1.0],
            [0.01, 0.01, 0.01],
        );
    };
    let base = if in_local_enu {
        [core_pos[0], core_pos[1] - 0.55, core_pos[2]]
    } else {
        [0.0, -0.50, 0.0]
    };
    let rotation = space_taxi_flight_rotation(core_yaw, core_pitch, keys_up, keys_down);
    // Keep nozzle base anchored at local z = -2.05 m inside the twin aft rocket bells under Z scaling.
    let nozzle_shift = quat_rotate(rotation, [0.0, 0.0, -2.05 * (1.0 - scale[2])]);
    let translation = [
        base[0] + nozzle_shift[0],
        base[1] + nozzle_shift[1],
        base[2] + nozzle_shift[2],
    ];
    upsert_single_placement(
        asset,
        super::super::space_taxi::BOOSTER_PLUME_SLUG,
        translation,
        rotation,
        scale,
    )
}
