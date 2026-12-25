//! Convertible craft and propulsion pod/plume/bubble placement updates.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn apply_convertible_craft_and_propulsion_placements(
    w: &mut World,
    in_local_enu: bool,
    spec: &crate::propulsion::CraftPropulsionSpec,
    craft_flying: bool,
    conversion_t: f64,
    hover_offset: f64,
    bank_roll_rad: f64,
    taxi_boarded: bool,
    third_person: bool,
    stage: crate::propulsion::PropulsionStage,
    warp_bubble_t: f64,
    core_pos: [f64; 3],
    core_yaw: f32,
    core_pitch: f32,
    keys_fwd: bool,
    keys_back: bool,
    keys_up: bool,
    keys_down: bool,
    keys_sprint: bool,
    nav_target_dir: Option<[f64; 3]>,
    space_clock_s: f64,
) -> bool {
    let mut dirty = false;
    let stow_pos = if in_local_enu {
        [core_pos[0], core_pos[1] - 500.0, core_pos[2]]
    } else {
        [0.0, -500.0, 0.0]
    };

    let key_climb = if keys_up { 0.22 } else { 0.0 } - if keys_down { 0.22 } else { 0.0 };
    let look_climb = -(core_pitch as f64 - super::super::space_taxi::CHASE_PITCH as f64);
    let flight_pitch = -(look_climb * 0.45 + key_climb).clamp(-0.38, 0.38);

    let craft_base = if in_local_enu {
        [
            core_pos[0],
            core_pos[1] - 0.95 + hover_offset,
            core_pos[2],
        ]
    } else {
        [0.0, -0.82 + 0.04 * (space_clock_s * 2.4).sin(), 0.0]
    };
    let craft_rot = quat_yaw_pitch_roll(
        core_yaw as f64 + std::f64::consts::PI,
        flight_pitch,
        bank_roll_rad,
    );

    // 1. Convertible craft chassis parts
    if craft_flying || conversion_t > 0.005 || !in_local_enu {
        let show_car = (craft_flying || conversion_t > 0.005) && third_person;
        let (car_t, car_q, car_sc) = if show_car {
            baked_mesh_placement_3d(
                spec.baked_origin,
                spec.baked_yaw_rad,
                craft_base,
                core_yaw as f64,
                flight_pitch,
                bank_roll_rad,
                [1.0, 1.0, 1.0],
            )
        } else if !in_local_enu {
            (stow_pos, [0.0, 0.0, 0.0, 1.0], [0.01, 0.01, 0.01])
        } else {
            ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.0; 3])
        };
        if car_sc[0] > 0.0 {
            for asset in &mut w.scene.assets {
                if asset.id.starts_with(&spec.chassis_asset_prefix) {
                    dirty |= upsert_single_placement(
                        asset,
                        &format!("live-{}", asset.id),
                        car_t,
                        car_q,
                        car_sc,
                    );
                }
            }
        }
    }

    // 2. Fold-out aero-orbital conversion pods
    if let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == spec.pods_slug)
    {
        if let Some(pod_sc) =
            crate::propulsion::conversion_pods_scale(if craft_flying || conversion_t > 0.005 {
                conversion_t
            } else {
                0.0
            })
            .filter(|_| third_person)
        {
            dirty |= upsert_single_placement(
                asset,
                &spec.pods_slug,
                craft_base,
                craft_rot,
                pod_sc,
            );
        } else {
            dirty |= upsert_single_placement(
                asset,
                &spec.pods_slug,
                stow_pos,
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            );
        }
    }

    // 3. Stage 2 Hall-Effect Ion Thruster Plumes
    let any_craft = craft_flying || taxi_boarded;
    let throttle_on = keys_fwd || keys_up || keys_sprint || nav_target_dir.is_some();
    if let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == spec.ion_plume_slug)
    {
        let eff_conv = if craft_flying {
            conversion_t
        } else if taxi_boarded {
            1.0
        } else {
            0.0
        };
        if let Some(ion_sc) = crate::propulsion::ion_plume_scale(
            stage,
            eff_conv,
            throttle_on && !keys_back,
            keys_sprint,
            space_clock_s,
        )
        .filter(|_| any_craft && third_person)
        {
            let base = if craft_flying {
                craft_base
            } else if in_local_enu {
                [core_pos[0], core_pos[1] - 0.55, core_pos[2]]
            } else {
                [0.0, -0.50, 0.0]
            };
            let nozzle_shift = quat_rotate(craft_rot, [0.0, 0.0, -2.35 * (1.0 - ion_sc[2])]);
            dirty |= upsert_single_placement(
                asset,
                &spec.ion_plume_slug,
                [
                    base[0] + nozzle_shift[0],
                    base[1] + nozzle_shift[1],
                    base[2] + nozzle_shift[2],
                ],
                craft_rot,
                ion_sc,
            );
        } else {
            dirty |= upsert_single_placement(
                asset,
                &spec.ion_plume_slug,
                stow_pos,
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            );
        }
    }

    // 4. Stage 3 Metric Warp Bubble
    if let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == spec.warp_bubble_slug)
    {
        if let Some((wb_sc, spin_rad)) =
            crate::propulsion::warp_bubble_scale_and_spin(warp_bubble_t, space_clock_s)
                .filter(|_| any_craft)
        {
            let base = if craft_flying {
                craft_base
            } else if in_local_enu {
                [core_pos[0], core_pos[1] - 0.55, core_pos[2]]
            } else {
                [0.0, -0.50, 0.0]
            };
            let q_spin = [0.0, 0.0, (spin_rad * 0.5).sin(), (spin_rad * 0.5).cos()];
            let q_wb = quat_mul(craft_rot, q_spin);
            dirty |= upsert_single_placement(
                asset,
                &spec.warp_bubble_slug,
                base,
                q_wb,
                wb_sc,
            );
        } else {
            dirty |= upsert_single_placement(
                asset,
                &spec.warp_bubble_slug,
                stow_pos,
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            );
        }
    }

    // 5. Non-Colliding Holographic Orbital Navigation Guide
    if let Some(asset) = w
        .scene
        .assets
        .iter_mut()
        .find(|a| a.id == spec.nav_guide_slug)
    {
        if let Some(dir) = nav_target_dir.filter(|_| any_craft) {
            let horiz = dir[0].hypot(dir[2]).max(1e-6);
            let nav_yaw = (-dir[0]).atan2(-dir[2]);
            let nav_pitch = -(dir[1] / horiz).atan().clamp(-0.95, 0.95);
            let q_nav = quat_yaw_pitch_roll(nav_yaw + std::f64::consts::PI, nav_pitch, 0.0);
            let base = if in_local_enu {
                [core_pos[0], core_pos[1] + 0.35, core_pos[2]]
            } else {
                [0.0, 0.35, 0.0]
            };
            let pulse = 1.0 + 0.06 * (space_clock_s * 4.5).sin();
            dirty |= upsert_single_placement(
                asset,
                &spec.nav_guide_slug,
                [
                    base[0] + dir[0] * 13.5,
                    base[1] + dir[1] * 13.5,
                    base[2] + dir[2] * 13.5,
                ],
                q_nav,
                [pulse, pulse, pulse],
            );
        } else {
            dirty |= upsert_single_placement(
                asset,
                &spec.nav_guide_slug,
                stow_pos,
                [0.0, 0.0, 0.0, 1.0],
                [0.01, 0.01, 0.01],
            );
        }
    }

    dirty
}


