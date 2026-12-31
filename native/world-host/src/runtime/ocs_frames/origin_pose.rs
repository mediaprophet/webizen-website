// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Single-authoritative [`OcsGalacticPose64`] reconciliation across all 6 regimes
//! (`LocalEnu` .. `GalacticMilkyWay`) and host full-XYZ floating-origin rebasing.

use super::origin::{
    cotter_datum_anchor, rebase_floating_origin_xyz, FloatingOrigin, OcsCosmicRegime,
    OcsGalacticPose64, OcsXyzRebaseDelta, OcsXyzRebaseTargets, ScaleRegime, WorldPos64,
    HYSTERESIS_BAND_FRACTION,
};
use super::tree::OcsFrameNode;

/// Classify an [`OcsGalacticPose64`] across the 6-regime cosmic continuum.
#[inline]
pub fn cosmic_regime_for_pose(pose: &OcsGalacticPose64) -> OcsCosmicRegime {
    pose.regime()
}

/// Resolve the authoritative split-precision [`OcsGalacticPose64`] of an [`OcsFrameNode`].
pub fn node_galactic_pose(node: &OcsFrameNode) -> OcsGalacticPose64 {
    if let Some(p) = node.pose_galactic {
        return p;
    }
    OcsGalacticPose64::from_local_enu_m(node.origin_world.to_array(), 0.0)
}

/// Update `origin` from a single authoritative observer/craft [`OcsGalacticPose64`],
/// keeping `origin.pose`, `origin.camera_world`, `origin.cosmic_regime`, and legacy
/// `origin.regime` locked in sync across all 6 regimes.
pub fn update_floating_origin_from_pose(
    origin: &mut FloatingOrigin,
    observer_pose: OcsGalacticPose64,
) -> OcsCosmicRegime {
    let norm = observer_pose.normalize();
    origin.pose = norm;
    let approx = norm.to_world_m_approx();
    origin.camera_world = WorldPos64::new(approx[0], approx[1], approx[2]);
    let radius_m = norm.distance_from_origin_m();
    origin.cosmic_regime = origin
        .cosmic_regime
        .update_with_hysteresis(radius_m, HYSTERESIS_BAND_FRACTION);
    origin.regime = ScaleRegime::from_cosmic_regime(origin.cosmic_regime);
    origin.cosmic_regime
}

/// Reconcile legacy `core.pos` and `convertible_craft.space_pos_m` strictly from the
/// single authoritative [`OcsGalacticPose64`], eliminating split-brain desynchronization
/// across all 6 regimes (`LocalEnu` .. `GalacticMilkyWay`).
///
/// - `core_pos` receives the exact anchor-relative `[x, y, z]` residual (`< 1 mm` precision
///   even when the observer is at `8.178 kpc` or `30 kpc` from origin).
/// - `space_pos_m` receives the world-space `f64` approximation matching `authoritative_pose`.
pub fn reconcile_core_and_space_pose(
    origin: &mut FloatingOrigin,
    authoritative_pose: OcsGalacticPose64,
    core_pos: &mut [f64; 3],
    space_pos_m: &mut [f64; 3],
) -> OcsCosmicRegime {
    let regime = update_floating_origin_from_pose(origin, authoritative_pose);
    *core_pos = origin.pose.relative_to_m(&origin.anchor_pose);
    *space_pos_m = origin.pose.to_world_m_approx();
    regime
}

/// Rebase `origin` atomically across X, Y (altitude), and Z via
/// [`qualia_geospatial::ocs_geodesy::rebase_floating_origin_xyz`], updating GPU tile
/// buffers, instance matrices, physics colliders, `anchor_pose`, `anchor_enu`,
/// `anchor_y_m`, `anchor_ecef_m`, and `rebase_count` in lockstep.
pub fn rebase_floating_origin_xyz_for_host(
    origin: &mut FloatingOrigin,
    observer_pose: &OcsGalacticPose64,
    targets: OcsXyzRebaseTargets<'_>,
) -> Option<OcsXyzRebaseDelta> {
    let threshold = if origin.rebase_threshold_m.is_finite() && origin.rebase_threshold_m > 0.0 {
        origin.rebase_threshold_m
    } else {
        super::origin::DEFAULT_ENU_REBASE_THRESHOLD_M
    };
    let delta = rebase_floating_origin_xyz(&mut origin.anchor_pose, observer_pose, threshold, targets)?;
    let anchor_approx = origin.anchor_pose.to_world_m_approx();
    origin.anchor_enu = [anchor_approx[0], anchor_approx[2]];
    origin.anchor_y_m = anchor_approx[1];
    origin.rebase_count = origin.rebase_count.saturating_add(1);
    origin.pose = observer_pose.normalize();
    let obs_approx = origin.pose.to_world_m_approx();
    origin.camera_world = WorldPos64::new(obs_approx[0], obs_approx[1], obs_approx[2]);
    origin.cosmic_regime = delta.regime;
    origin.regime = ScaleRegime::from_cosmic_regime(delta.regime);
    if matches!(delta.regime, OcsCosmicRegime::LocalEnu | OcsCosmicRegime::PlanetaryOrbit) {
        let ecef = cotter_datum_anchor().enu_to_ecef_m([
            origin.anchor_enu[0],
            origin.anchor_enu[1],
            origin.anchor_y_m,
        ]);
        origin.anchor_ecef_m = [ecef.x, ecef.y, ecef.z];
    }
    Some(delta)
}

/// Convert a pose-relative displacement to `f32` GPU coordinates relative to `origin.anchor_pose`.
#[inline]
pub fn pose_to_render_f32(pose: &OcsGalacticPose64, origin: &FloatingOrigin) -> [f32; 3] {
    pose.relative_to_f32(&origin.anchor_pose)
}
