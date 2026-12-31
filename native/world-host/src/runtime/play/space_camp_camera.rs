// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Orbital / heliocentric scene placement updates and Star Taxi 6-DOF flight camera via `CameraDirector`.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn apply_space_camp_scene_and_camera(
    state: &Shared,
    w: &mut World,
    ctx: SpaceCampTickCtx<'_>,
) -> Result<(), JsValue> {
    let dt_s = ctx.dt_s;
    let regime_now = ctx.regime_now;
    let alt_now = ctx.alt_now;
    let core_pos = ctx.core_pos;
    let mut core_yaw = ctx.core_yaw;
    let mut core_pitch = ctx.core_pitch;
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
    let moved = ctx.moved;
    let selected_path = ctx.selected_path;
    let active_frame_id = ctx.active_frame_id;
    let taxi_boarded = ctx.taxi_boarded;
    let keys_fwd = ctx.keys_fwd;
    let keys_back = ctx.keys_back;
    let keys_up = ctx.keys_up;
    let keys_down = ctx.keys_down;
    let keys_sprint = ctx.keys_sprint;
    request_celestial_stream(state, w);
    let mut dirty = apply_celestial_scene_placements(w, space_clock_s);

    let target_mesh_id = active_frame_id.as_deref().and_then(|fid| {
        super::super::celestial_bodies::CELESTIAL_ASSETS
            .iter()
            .find(|spec| spec.frame_id == fid)
            .map(|spec| spec.mesh_id)
    });
    let mut space_nav_dir: Option<[f64; 3]> = None;
    if let Some(mesh_id) = target_mesh_id {
        if let Some(p) = w
            .scene
            .assets
            .iter()
            .find(|a| a.id == mesh_id)
            .and_then(|a| a.placements.first())
            .filter(|p| !p.id.starts_with("stowed-"))
        {
            let [tx, ty, tz] = p.translation;
            let len = (tx * tx + ty * ty + tz * tz).sqrt();
            if len > 1.0 && selected_path.is_some() {
                space_nav_dir = Some([tx / len, ty / len, tz / len]);
            }
            if moved && w.drag.is_none() && selected_path.is_some() {
                let horiz = tx.hypot(tz);
                if horiz > 1.0 {
                    let desired_yaw = (-tx).atan2(-tz) as f32;
                    let body_pitch = -(ty / horiz).atan() as f32;
                    let desired_pitch = (body_pitch + 0.12).clamp(-0.85, 0.85);
                    if desired_yaw.is_finite() && core_yaw.is_finite() && desired_pitch.is_finite() {
                        let dyaw = wrap_angle_pi((desired_yaw - core_yaw) as f64) as f32;
                        let turn_t = (dt_s * 3.2).clamp(0.0, 1.0) as f32;
                        core_yaw += dyaw * turn_t;
                        core_pitch += (desired_pitch - core_pitch) * turn_t;
                        super::super::locomotion::with_core_mut(|core| {
                            core.yaw = core_yaw;
                            core.pitch = core_pitch;
                        });
                    }
                }
            }
        }
    }

    if craft_flying {
        for slug in [
            super::super::space_taxi::PLAYABLE_SLUG,
            super::super::space_taxi::EVA_PILOT_SLUG,
        ] {
            if let Some(asset) = w.scene.assets.iter_mut().find(|a| a.id == slug) {
                if !asset.placements.is_empty() {
                    asset.placements.clear();
                    dirty = true;
                }
            }
        }
    } else {
        dirty |= apply_space_taxi_placement(
            w,
            false,
            taxi_boarded,
            third_person,
            core_pos,
            core_yaw,
            core_pitch,
            keys_up,
            keys_down,
        );
        dirty |= apply_eva_pilot_placement(
            w,
            false,
            taxi_boarded,
            third_person,
            core_pos,
            core_yaw,
            core_pitch,
            keys_up,
            keys_down,
        );
    }

    dirty |= apply_booster_plume_placement(
        w,
        false,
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
    dirty |= apply_convertible_craft_and_propulsion_placements(
        w,
        false,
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
        space_nav_dir,
        space_clock_s,
    );
    if dirty && !w.upload.is_null() {
        let should_flush = PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if moved || br.last_celestial_flush_s < 0.0 || (space_clock_s - br.last_celestial_flush_s) >= 0.05 {
                br.last_celestial_flush_s = space_clock_s;
                true
            } else {
                false
            }
        });
        if should_flush {
            flush_resident_instances(w);
        }
    }

    let (cam_mode, cam_yaw_off, cam_pitch_preset, cam_zoom_preset) = PLAY_BRIDGE.with(|b| {
        let br = b.borrow();
        (
            br.star_taxi_cam_mode.clone(),
            br.star_taxi_cam_yaw_off,
            br.star_taxi_cam_pitch,
            br.star_taxi_cam_zoom,
        )
    });
    let is_cockpit_flight = !third_person || cam_mode == "cockpit";
    let (chase_target, chase_zoom, desired_yaw, desired_pitch) = if is_cockpit_flight {
        (
            [0.0, 0.32, 0.0],
            0.06_f32,
            core_yaw,
            (core_pitch + 0.04).clamp(-0.85, 0.85),
        )
    } else if cam_mode == "thruster" {
        (
            [0.0, 0.15, 0.0],
            cam_zoom_preset,
            core_yaw + cam_yaw_off,
            (core_pitch * 0.25 + cam_pitch_preset).clamp(0.06, 0.65),
        )
    } else {
        (
            [0.0, 0.45, 0.0],
            cam_zoom_preset,
            core_yaw + cam_yaw_off,
            (core_pitch * 0.35 + cam_pitch_preset).clamp(0.14, 0.72),
        )
    };
    w.camera.target = chase_target;
    if current_mode() != MovementMode::ObserveOrbit {
        w.camera.yaw = desired_yaw;
        w.camera.pitch = desired_pitch;
    } else if w.drag.is_none() && w.camera.pitch < 0.14 {
        w.camera.pitch = cam_pitch_preset.max(0.14);
    }
    w.camera.zoom = chase_zoom;
    w.goal = w.camera.clone();
    super::super::locomotion::with_core_mut(|core| {
        core.fly_zoom = chase_zoom;
        core.last_camera_target = w.goal.target;
    });
    let roll_f = if is_cockpit_flight {
        bank_roll_rad as f32
    } else {
        (bank_roll_rad * 0.35) as f32
    };
    let base_flight_fov = if stage == crate::propulsion::PropulsionStage::MetricWarp {
        66.0_f32
    } else {
        54.0_f32
    };
    let (vw, vh) = super::super::camera_director::canvas_viewport_dims(&w.canvas);
    let (flight_fov, _) =
        super::super::camera_director::resolve_hor_plus_fov(vw, vh, base_flight_fov);
    let (near_m, far_m) = super::super::celestial_bodies::recommended_camera_near_far_m(alt_now);
    if current_mode() != MovementMode::ObserveOrbit && (is_cockpit_flight || roll_f.abs() > 1e-4) {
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
        let _ = super::super::camera_director::commit_frame_pose_global(
            &mut w.portal,
            w.last_frame,
            super::super::camera_director::CameraPoseCommit {
                mode: super::super::camera_director::CameraMode::Flight6Dof,
                eye: [eye[0] as f32, eye[1] as f32, eye[2] as f32],
                quat,
                orbit_target: None,
                force_6dof: true,
                yaw: w.camera.yaw,
                pitch: w.camera.pitch,
                zoom: w.camera.zoom,
                fov_y_deg: flight_fov,
                viewport_w: vw,
                viewport_h: vh,
                near_m,
                far_m,
                occluded: false,
                hit_rays: 0,
                pitch_whip_rad: 0.0,
                cockpit_lag_m: 0.0,
                eye_pivot_offset_m: 0.0,
            },
            w.reduced,
        );
    } else {
        let (eye, quat) = super::super::camera_director::orbit_camera_to_pose_6dof(
            w.camera.target,
            w.camera.yaw,
            w.camera.pitch,
            w.camera.zoom,
        );
        super::super::camera_director::commit_frame_pose_global(
            &mut w.portal,
            w.last_frame,
            super::super::camera_director::CameraPoseCommit {
                mode: super::super::camera_director::CameraMode::Flight6Dof,
                eye,
                quat,
                orbit_target: Some(w.camera.target),
                force_6dof: false,
                yaw: w.camera.yaw,
                pitch: w.camera.pitch,
                zoom: w.camera.zoom,
                fov_y_deg: flight_fov,
                viewport_w: vw,
                viewport_h: vh,
                near_m,
                far_m,
                occluded: false,
                hit_rays: 0,
                pitch_whip_rad: 0.0,
                cockpit_lag_m: 0.0,
                eye_pivot_offset_m: w.camera.zoom,
            },
            w.reduced,
        )?;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let dome_opacity = super::super::celestial_sky::star_dome_opacity(regime_now, alt_now, true);
        let show_labels = super::super::instruments::space_weather_hud::star_labels_visible();
        PLAY_BRIDGE.with(|b| {
            let mut br = b.borrow_mut();
            if moved
                || br.last_star_dome_render_s < 0.0
                || (space_clock_s - br.last_star_dome_render_s) >= 0.066
            {
                br.last_star_dome_render_s = space_clock_s;
                br.star_dome.render_overlay_dom(
                    dome_opacity > 0.01,
                    dome_opacity,
                    w.camera.yaw,
                    w.camera.pitch,
                    show_labels,
                );
            }
        });
        let swx = super::super::instruments::space_weather_hud::current_snapshot();
        super::super::instruments::space_weather_hud::sync_aurora_veil(
            super::super::instruments::space_weather_hud::aurora_veil_user_enabled()
                && swx.aurora_australis_active(),
            swx.kp_index,
            true,
        );
    }
    Ok(())
}
