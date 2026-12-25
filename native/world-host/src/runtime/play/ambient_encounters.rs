//! Emergent idle ambient wildlife encounters (Field Studio / Community Grounds).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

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
            &act_snap,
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
                    live_ground_at(x, z, region.as_deref())
                }
            },
        );
        if upd.active && in_cotter_catchment {
            for list in [
                &mut upd.magpie_placements,
                &mut upd.roo_graze_placements,
                &mut upd.roo_play_placements,
            ] {
                for p in list.iter_mut() {
                    if !super::super::instances::is_stowed_scale(p.scale) {
                        let dry_x = enforce_cotter_habitat_xz(
                            p.translation[0],
                            p.translation[2],
                            act_snap.anchor_pos[0],
                            act_snap.anchor_pos[2],
                            FaunaHabitatKind::TerrestrialDry,
                            true,
                        );
                        if (dry_x - p.translation[0]).abs() > 1e-4 {
                            p.translation[0] = dry_x;
                            p.translation[1] =
                                live_ground_at(dry_x, p.translation[2], region.as_deref());
                        }
                    }
                }
            }
        }
        for asset in &mut w.scene.assets {
            if asset.id == act_snap.policy.magpie_slug {
                let already_stowed = !upd.active
                    && asset
                        .placements
                        .first()
                        .map(|p| super::super::instances::is_stowed_scale(p.scale))
                        .unwrap_or(false);
                if !already_stowed {
                    asset.placements = upd.magpie_placements.clone();
                    changed = true;
                }
            } else if asset.id == act_snap.policy.kangaroo_graze_slug {
                let already_stowed = !upd.active
                    && asset
                        .placements
                        .first()
                        .map(|p| super::super::instances::is_stowed_scale(p.scale))
                        .unwrap_or(false);
                if !already_stowed {
                    asset.placements = upd.roo_graze_placements.clone();
                    changed = true;
                }
            } else if asset.id == act_snap.policy.kangaroo_play_slug {
                let already_stowed = !upd.active
                    && asset
                        .placements
                        .first()
                        .map(|p| super::super::instances::is_stowed_scale(p.scale))
                        .unwrap_or(false);
                if !already_stowed {
                    asset.placements = upd.roo_play_placements.clone();
                    changed = true;
                }
            }
        }
        if upd.active {
            pending_clips.push(("magpie_root".to_string(), upd.magpie_clip.to_string()));
            pending_clips.push(("roo_graze_root".to_string(), upd.roo_graze_clip.to_string()));
            pending_clips.push(("roo_bound_root".to_string(), upd.roo_play_clip.to_string()));
        }
    changed
}
