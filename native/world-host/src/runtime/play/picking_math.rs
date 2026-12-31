// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Screen-space hit testing, world-to-screen projection, and HTML class toggle helper.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;

pub(super) fn nearest_asset(w: &World, x: f32, y: f32, width: u32, height: u32) -> Option<(String, String)> {
    if width == 0 || height == 0 {
        return None;
    }
    let aspect = width as f32 / height as f32;
    let vp = orbit_view_projection_hor_plus(
        w.camera.yaw,
        w.camera.pitch,
        w.camera.zoom,
        w.camera.target,
        aspect,
        0.05,
        25_000.0,
        CAMERA_TAN_HALF_FOV,
        DEFAULT_MIN_HORIZ_FOV_RAD,
    );
    let slop = (PICK_SLOP_FRAC * (width.min(height) as f32)).clamp(PICK_SLOP_MIN, PICK_SLOP_MAX);
    let uploaded = uploaded_ids(w);
    let mut best_group: Option<(f32, f32, String, String)> = None;
    let mut best_any: Option<(f32, f32, String, String)> = None;
    let in_walk = super::super::locomotion::current_mode()
        == super::super::locomotion::MovementMode::WalkExplore;
    for asset in &w.scene.assets {
        if asset.id == "gpu-suffix"
            || asset.id == "habitat-terrain"
            || asset.id.starts_with("catchment-600m-")
            || (in_walk
                && matches!(
                    asset.id.as_str(),
                    "player-explorer-male"
                        | "player-explorer-female"
                        | "homo-sapiens-lod0"
                        | "homo-sapiens-lod1"
                        | "homo-sapiens-lod2"
                ))
        {
            continue;
        }
        if let Some(ids) = uploaded.as_ref() {
            if !ids.contains(asset.id.as_str()) {
                continue;
            }
        }
        let has_placement = !asset.placements.is_empty();
        let extra = w
            .macros
            .as_ref()
            .map(|live| live.overlay(&asset.id, has_placement))
            .unwrap_or([0.; 3]);
        let grouped = w
            .macros
            .as_ref()
            .and_then(|live| live.group_id_for_asset(&asset.id))
            .is_some();
        if has_placement {
            for placement in &asset.placements {
                if placement.translation[1] < -200.0 || placement.scale[0] < 0.05 {
                    continue;
                }
                consider_point(
                    &vp,
                    [
                        (placement.translation[0] + extra[0]) as f32,
                        (placement.translation[1] + extra[1]) as f32,
                        (placement.translation[2] + extra[2]) as f32,
                    ],
                    x,
                    y,
                    width as f32,
                    height as f32,
                    slop,
                    grouped,
                    placement.id.clone(),
                    asset.id.clone(),
                    &mut best_group,
                    &mut best_any,
                );
            }
        } else {
            consider_point(
                &vp,
                [extra[0] as f32, extra[1] as f32, extra[2] as f32],
                x,
                y,
                width as f32,
                height as f32,
                slop,
                grouped,
                asset.id.clone(),
                asset.id.clone(),
                &mut best_group,
                &mut best_any,
            );
        }
    }
    best_group
        .or(best_any)
        .map(|(_, _, placement, asset)| (placement, asset))
}

pub(super) fn uploaded_ids(w: &World) -> Option<BTreeSet<&str>> {
    let parts = w.upload.get("parts")?.as_array()?;
    if parts.is_empty() {
        return None;
    }
    Some(
        parts
            .iter()
            .filter_map(|part| part.get("id").and_then(Value::as_str))
            .collect(),
    )
}

pub(super) fn consider_point(
    vp: &[[f32; 4]; 4],
    world: [f32; 3],
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    slop: f32,
    grouped: bool,
    placement_id: String,
    asset_id: String,
    best_group: &mut Option<(f32, f32, String, String)>,
    best_any: &mut Option<(f32, f32, String, String)>,
) {
    let Some((sx, sy, depth)) = screen_from_world(vp, world, width, height) else {
        return;
    };
    let dist = (sx - x).hypot(sy - y);
    if dist > slop {
        return;
    }
    let candidate = (dist, depth, placement_id, asset_id);
    if grouped {
        if better_hit(&candidate, best_group.as_ref()) {
            *best_group = Some(candidate);
        }
    } else if better_hit(&candidate, best_any.as_ref()) {
        *best_any = Some(candidate);
    }
}

pub(super) fn better_hit(candidate: &(f32, f32, String, String), current: Option<&(f32, f32, String, String)>) -> bool {
    let Some(current) = current else {
        return true;
    };
    candidate.0 + candidate.1 * 0.01 < current.0 + current.1 * 0.01
}

pub(super) fn screen_from_world(
    vp: &[[f32; 4]; 4],
    p: [f32; 3],
    width: f32,
    height: f32,
) -> Option<(f32, f32, f32)> {
    let clip_x = vp[0][0] * p[0] + vp[1][0] * p[1] + vp[2][0] * p[2] + vp[3][0];
    let clip_y = vp[0][1] * p[0] + vp[1][1] * p[1] + vp[2][1] * p[2] + vp[3][1];
    let clip_z = vp[0][2] * p[0] + vp[1][2] * p[1] + vp[2][2] * p[2] + vp[3][2];
    let clip_w = vp[0][3] * p[0] + vp[1][3] * p[1] + vp[2][3] * p[2] + vp[3][3];
    if !clip_w.is_finite() || clip_w.abs() < 1e-6 {
        return None;
    }
    let ndc_x = clip_x / clip_w;
    let ndc_y = clip_y / clip_w;
    let ndc_z = clip_z / clip_w;
    if !ndc_x.is_finite() || !ndc_y.is_finite() || !ndc_z.is_finite() {
        return None;
    }
    if ndc_z < 0.0 || ndc_z > 1.0 {
        return None;
    }
    Some((
        (ndc_x * 0.5 + 0.5) * width,
        (0.5 - ndc_y * 0.5) * height,
        ndc_z,
    ))
}

pub(crate) fn html_class(add: bool, name: &str) {
    let Some(el) = doc().document_element() else {
        return;
    };
    let mut classes: Vec<String> = el
        .class_name()
        .split_whitespace()
        .filter(|c| *c != name)
        .map(str::to_string)
        .collect();
    if add {
        classes.push(name.to_string());
    }
    el.set_class_name(&classes.join(" "));
}


