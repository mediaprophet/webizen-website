// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Emergent idle ambient wildlife encounters (Field Studio / Community Grounds)
//! driven directly from `runtime::ethology::LivingEthologyWorld` (`EthologyMobScheduler`),
//! omitting hidden placements cleanly when inactive (`REQ-RIG-03`, `MAJOR #6`, `MEDIUM #3`).

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn apply_ambient_encounters(
    w: &mut World,
    rig: &VehicleRig,
    anim_s: f64,
    is_dusk: bool,
    in_cotter_catchment: bool,
    region: Option<&super::super::drive_region::DriveRegion>,
    act_snap: &super::super::proximity_scheduler::ProximityActivitySnapshot,
    pending_clips: &mut Vec<(String, String)>,
) -> bool {
    let mut changed = false;
    let avoid_car = [rig.x, rig.z];
    let avoid_trailer = if rig.trailer_present {
        [rig.trailer.x, rig.trailer.z]
    } else {
        [rig.x, rig.z]
    };
    let mut upd = super::super::proximity_scheduler::compute_ambient_encounter_update(
        act_snap,
        anim_s,
        is_dusk,
        avoid_car,
        avoid_trailer,
        |x, z| {
            if in_cotter_catchment
                && (x - super::super::locomotion::catchment_river_x(z)).abs() < 9.2
            {
                0.12
            } else {
                live_ground_at(x, z, region)
            }
        },
    );

    if !upd.active {
        for asset in &mut w.scene.assets {
            if asset.id == act_snap.policy.magpie_slug
                || asset.id == act_snap.policy.kangaroo_graze_slug
                || asset.id == act_snap.policy.kangaroo_play_slug
            {
                if !asset.placements.is_empty() {
                    asset.placements.clear();
                    changed = true;
                }
            }
        }
        return changed;
    }

    // Drive ALL active magpies and kangaroos directly from `EthologyMobScheduler` poses
    // (using `upd` only for emergence scale, initial spawn anchors, and vertical hop arc).
    let (magpie_clip, graze_clip, play_clip) = super::super::ethology::ETHOLOGY_STATE.with(|s| {
        let mut st = s.borrow_mut();
        let sync_group = |world: &mut super::super::ethology::LivingEthologyWorld,
                          slug: &str,
                          list: &mut [super::super::instances::Placement],
                          hab: u8,
                          patrol_r: f64|
         -> &'static str {
            let mut clip = "walk";
            for (idx, p) in list.iter_mut().enumerate() {
                let gy_base = live_ground_at(p.translation[0], p.translation[2], region);
                let agl = (p.translation[1] - gy_base).max(0.0);
                if let Ok(actor_idx) = world.ensure_actor(
                    slug,
                    idx,
                    [p.translation[0], p.translation[2]],
                    patrol_r,
                    hab,
                    gy_base,
                ) {
                    if let Some(a) = world.actors().get(actor_idx) {
                        let mut x = a.pos_xz[0];
                        let z = a.pos_xz[1];
                        if in_cotter_catchment && hab == super::super::ethology::HABITAT_TERRESTRIAL_DRY {
                            x = enforce_cotter_habitat_xz(
                                x,
                                z,
                                act_snap.anchor_pos[0],
                                act_snap.anchor_pos[2],
                                FaunaHabitatKind::TerrestrialDry,
                                true,
                            );
                        }
                        let (cx, cz) = clamp_outside_camp_obstacles(x, z, 0.72);
                        let gy = live_ground_at(cx, cz, region);
                        p.translation = [cx, gy + agl, cz];
                        p.rotation = quat_yaw_pitch_roll(a.yaw_rad, 0.0, 0.0);
                        if idx == 0 {
                            clip = super::super::ethology::posture_to_clip(a.active_posture);
                        }
                    }
                }
            }
            clip
        };

        let mc = sync_group(
            &mut st.world,
            &act_snap.policy.magpie_slug,
            &mut upd.magpie_placements,
            super::super::ethology::HABITAT_AVIAN_ARBOREAL,
            9.0,
        );
        let gc = sync_group(
            &mut st.world,
            &act_snap.policy.kangaroo_graze_slug,
            &mut upd.roo_graze_placements,
            super::super::ethology::HABITAT_TERRESTRIAL_DRY,
            11.0,
        );
        let pc = sync_group(
            &mut st.world,
            &act_snap.policy.kangaroo_play_slug,
            &mut upd.roo_play_placements,
            super::super::ethology::HABITAT_TERRESTRIAL_DRY,
            12.0,
        );
        (mc, gc, pc)
    });

    for asset in &mut w.scene.assets {
        if asset.id == act_snap.policy.magpie_slug {
            asset.placements = upd.magpie_placements.clone();
            changed = true;
        } else if asset.id == act_snap.policy.kangaroo_graze_slug {
            asset.placements = upd.roo_graze_placements.clone();
            changed = true;
        } else if asset.id == act_snap.policy.kangaroo_play_slug {
            asset.placements = upd.roo_play_placements.clone();
            changed = true;
        }
    }
    pending_clips.push(("magpie_root".to_string(), magpie_clip.to_string()));
    pending_clips.push(("roo_graze_root".to_string(), graze_clip.to_string()));
    pending_clips.push(("roo_bound_root".to_string(), play_clip.to_string()));
    changed
}
