// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Terrestrial (ScaleRegime::LocalEnu) branch of the space-camp tick.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn tick_space_camp_local_enu(
    state: &Shared,
    w: &mut World,
    ctx: &SpaceCampTickCtx<'_>,
) -> Result<(), JsValue> {
    let alt_now = ctx.alt_now;
    let regime_now = ctx.regime_now;
    let core_pos = ctx.core_pos;
    let core_yaw = ctx.core_yaw;
    let core_pitch = ctx.core_pitch;
    let third_person = ctx.third_person;
    let space_clock_s = ctx.space_clock_s;
    let craft_spec = ctx.craft_spec;
    let craft_flying = ctx.craft_flying;
    let conversion_t = ctx.conversion_t;
    let hover_offset = ctx.hover_offset;
    let bank_roll_rad = ctx.bank_roll_rad;
    let stage = ctx.stage;
    let warp_bubble_t = ctx.warp_bubble_t;
    let booster_stage_active = ctx.booster_stage_active;
    let is_dusk_or_night = ctx.is_dusk_or_night;
    let moved = ctx.moved;
    let selected_path = ctx.selected_path.as_deref();
    let taxi_boarded = ctx.taxi_boarded;
    let keys_fwd = ctx.keys_fwd;
    let keys_back = ctx.keys_back;
    let keys_up = ctx.keys_up;
    let keys_down = ctx.keys_down;
    let keys_sprint = ctx.keys_sprint;
        let was_celestial = w.celestial_js_assets.is_some();
        if was_celestial
            || w.scene
                .assets
                .iter()
                .any(|a| super::super::celestial_bodies::is_celestial_mesh_id(&a.id))
        {
            w.celestial_js_assets = None;
            let has_resident_js = w.resident_js_assets.is_some();
            let pilot_in_resident =
                super::super::dynamic_world::resident_has_id(w, super::super::space_taxi::EVA_PILOT_SLUG);
            let plume_in_resident =
                super::super::dynamic_world::resident_has_id(w, super::super::space_taxi::BOOSTER_PLUME_SLUG);
            let taxi_in_resident =
                super::super::dynamic_world::resident_has_id(w, super::super::space_taxi::PLAYABLE_SLUG);
            let pods_in_resident =
                super::super::dynamic_world::resident_has_id(w, &craft_spec.pods_slug);
            let ion_in_resident =
                super::super::dynamic_world::resident_has_id(w, &craft_spec.ion_plume_slug);
            let warp_in_resident =
                super::super::dynamic_world::resident_has_id(w, &craft_spec.warp_bubble_slug);
            let nav_in_resident =
                super::super::dynamic_world::resident_has_id(w, &craft_spec.nav_guide_slug);
            let male_in_resident =
                super::super::dynamic_world::resident_has_id(w, "player-explorer-male");
            let female_in_resident =
                super::super::dynamic_world::resident_has_id(w, "player-explorer-female");
            w.scene.assets.retain(|a| {
                if super::super::celestial_bodies::is_celestial_mesh_id(&a.id) {
                    return false;
                }
                if was_celestial {
                    if a.id == super::super::space_taxi::EVA_PILOT_SLUG {
                        return pilot_in_resident;
                    }
                    if a.id == super::super::space_taxi::BOOSTER_PLUME_SLUG {
                        return plume_in_resident;
                    }
                    if a.id == craft_spec.pods_slug {
                        return pods_in_resident;
                    }
                    if a.id == craft_spec.ion_plume_slug {
                        return ion_in_resident;
                    }
                    if a.id == craft_spec.warp_bubble_slug {
                        return warp_in_resident;
                    }
                    if a.id == craft_spec.nav_guide_slug {
                        return nav_in_resident;
                    }
                    if has_resident_js && a.id == super::super::space_taxi::PLAYABLE_SLUG {
                        return taxi_in_resident;
                    }
                    if has_resident_js && a.id == "player-explorer-male" {
                        return male_in_resident;
                    }
                    if has_resident_js && a.id == "player-explorer-female" {
                        return female_in_resident;
                    }
                    if has_resident_js && a.id.starts_with("ambient-") {
                        return false;
                    }
                }
                true
            });
        }
        if w.ewm.is_some() {
            request_local_river_habitat_stream(state, w);
            request_local_explorer_stream(state, w);
        }
        if taxi_boarded {
            request_local_pilot_stream(state, w);
            request_local_plume_stream(state, w);
            request_local_propulsion_kit_stream(state, w);
        } else if craft_flying || conversion_t > 0.005 {
            request_local_plume_stream(state, w);
            request_local_propulsion_kit_stream(state, w);
        }
        let local_nav_dir = if selected_path.is_some() {
            Some([0.0, 0.45, -0.893])
        } else {
            None
        };
        let mut local_dirty = apply_space_taxi_placement(
            w,
            true,
            taxi_boarded,
            third_person,
            core_pos,
            core_yaw,
            core_pitch,
            keys_up,
            keys_down,
        );
        local_dirty |= apply_eva_pilot_placement(
            w,
            true,
            taxi_boarded,
            third_person,
            core_pos,
            core_yaw,
            core_pitch,
            keys_up,
            keys_down,
        );
        local_dirty |= apply_booster_plume_placement(
            w,
            true,
            (taxi_boarded || craft_flying) && booster_stage_active,
            third_person,
            core_pos,
            core_yaw,
            core_pitch,
            keys_fwd,
            keys_back,
            keys_up,
            keys_down,
            keys_sprint,
            space_clock_s,
        );
        local_dirty |= apply_convertible_craft_and_propulsion_placements(
            w,
            true,
            craft_spec,
            craft_flying,
            conversion_t,
            hover_offset,
            bank_roll_rad,
            taxi_boarded,
            third_person,
            stage,
            warp_bubble_t,
            core_pos,
            core_yaw,
            core_pitch,
            keys_fwd,
            keys_back,
            keys_up,
            keys_down,
            keys_sprint,
            local_nav_dir,
            space_clock_s,
        );
        if !taxi_boarded && !craft_flying {
            for asset in &mut w.scene.assets {
                if is_thruster_plume_asset_id(&asset.id) && !asset.placements.is_empty() {
                    asset.placements.clear();
                    local_dirty = true;
                }
            }
        }
        if !w.upload.is_null() && local_dirty {
            flush_resident_instances(w);
        }
        if (taxi_boarded || craft_flying) && current_mode() == MovementMode::FlyGlide {
            let chase_zoom = if third_person {
                super::super::space_taxi::CHASE_ZOOM
            } else {
                0.06_f32
            };
            w.camera.target = [
                core_pos[0] as f32,
                (core_pos[1] + if third_person { 0.15 } else { 0.32 }) as f32,
                core_pos[2] as f32,
            ];
            w.camera.yaw = core_yaw;
            w.camera.pitch = core_pitch;
            w.camera.zoom = chase_zoom;
            w.goal = w.camera.clone();
            super::super::locomotion::with_core_mut(|core| {
                core.fly_zoom = chase_zoom;
                core.last_camera_target = w.goal.target;
            });
            let roll_f = if third_person {
                (bank_roll_rad * 0.35) as f32
            } else {
                bank_roll_rad as f32
            };
            if !third_person || roll_f.abs() > 1e-4 {
                let eye = crate::camera_boundary::orbit_eye_xyz(
                    [
                        w.camera.target[0] as f64,
                        w.camera.target[1] as f64,
                        w.camera.target[2] as f64,
                    ],
                    w.camera.yaw as f64,
                    w.camera.pitch as f64,
                    w.camera.zoom as f64,
                );
                let quat = crate::camera_boundary::pose_6dof_quat_from_yaw_pitch_roll(
                    w.camera.yaw,
                    w.camera.pitch,
                    roll_f,
                );
                let (vw, vh) = super::super::camera_director::canvas_viewport_dims(&w.canvas);
                let (fov_y, _) =
                    super::super::camera_director::resolve_hor_plus_fov(vw, vh, 52.0);
                let rev_z = w.portal.is_reverse_z_infinite();
                super::super::camera_director::with_director_mut(|d| {
                    d.record_frame_telemetry(
                        super::super::camera_director::CameraMode::Flight6Dof,
                        [eye[0] as f32, eye[1] as f32, eye[2] as f32],
                        quat,
                        w.camera.yaw,
                        w.camera.pitch,
                        w.camera.zoom,
                        fov_y,
                        vw,
                        vh,
                        0.05,
                        250_000.0,
                        false,
                        0,
                        0.0,
                        0.0,
                        0.0,
                        rev_z,
                    );
                });
                super::super::camera_director::apply_pose_with_transition(
                    &mut w.portal,
                    w.last_frame,
                    [eye[0] as f32, eye[1] as f32, eye[2] as f32],
                    quat,
                    fov_y,
                    0.05,
                    w.reduced,
                );
            } else {
                set_camera(w)?;
            }
        } else if moved {
            super::super::locomotion::with_core_mut(|core| {
                w.camera.yaw = core.yaw;
                w.camera.pitch = core.pitch;
                w.camera.zoom = core.active_zoom();
                w.camera.target = core.eye_target();
                w.goal = w.camera.clone();
                core.last_camera_target = w.camera.target;
            });
            set_camera(w)?;
        }
        #[cfg(target_arch = "wasm32")]
        {
            let dome_opacity =
                super::super::celestial_sky::star_dome_opacity(regime_now, alt_now, is_dusk_or_night);
            let show_labels = super::super::instruments::space_weather_hud::star_labels_visible();
            PLAY_BRIDGE.with(|b| {
                b.borrow_mut().star_dome.render_overlay_dom(
                    dome_opacity > 0.01,
                    dome_opacity,
                    w.camera.yaw,
                    w.camera.pitch,
                    show_labels,
                );
            });
            let swx = super::super::instruments::space_weather_hud::current_snapshot();
            super::super::instruments::space_weather_hud::sync_aurora_veil(
                super::super::instruments::space_weather_hud::aurora_veil_user_enabled()
                    && swx.aurora_australis_active()
                    && is_dusk_or_night,
                swx.kp_index,
                false,
            );
        }
    Ok(())
}
