// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Slope-conforming subterranean root plate burial and trunk soil snapping.

use super::types::Placement;

/// Default topsoil cover depth (metres) above the uppermost subterranean root plate
/// so lateral roots remain buried on steep montane slopes.
pub const DEFAULT_ROOT_SOIL_COVER_M: f64 = 0.38;

/// Subterranean 5-order root plate & mycorrhizal network transform aligned to the
/// terrain surface normal and sunk below the downhill slope face.
///
/// Above-ground tree trunks remain vertical (geotropic) via
/// [`super::derive_placement_from_state64`], while subterranean root plates use
/// [`compute_slope_conforming_root_transform`] so no root crown or lateral root
/// ever pokes into mid-air on the downhill side of a slope.
#[derive(Clone, Debug, PartialEq)]
pub struct SlopeRootPlacement {
    /// World-space `[x, y, z]` origin for the subterranean root plate.
    pub root_translation: [f64; 3],
    /// Unit quaternion `[x, y, z, w]` pitching local `+Y` onto `terrain_normal`.
    pub root_rotation: [f64; 4],
    /// Vertical burial sink applied (`sin(slope_rad) * radius + tan(slope_rad).min(1.8) * radius * 0.35 + soil_cover_m`).
    pub sink_depth_m: f64,
    /// Topsoil cover margin applied (metres).
    pub soil_cover_m: f64,
    /// Effective slope angle in radians (`[0, FRAC_PI_2)`).
    pub slope_rad: f64,
    /// Normalized upward-facing terrain surface normal `[nx, ny, nz]`.
    pub terrain_normal: [f64; 3],
}

/// Normalize a terrain surface normal, guaranteeing a finite unit vector with `ny > 0`.
fn normalize_upward_normal(n: [f32; 3]) -> [f64; 3] {
    if !n.iter().all(|v| v.is_finite()) {
        return [0.0, 1.0, 0.0];
    }
    let mut nx = n[0] as f64;
    let mut ny = n[1] as f64;
    let mut nz = n[2] as f64;
    if ny < 0.0 {
        nx = -nx;
        ny = -ny;
        nz = -nz;
    }
    let len = (nx * nx + ny * ny + nz * nz).sqrt();
    if len < 1e-9 || !len.is_finite() {
        return [0.0, 1.0, 0.0];
    }
    [nx / len, ny / len, nz / len]
}

/// Shortest-arc unit quaternion `[x, y, z, w]` rotating `+Y = [0, 1, 0]` to unit `normal` (`ny >= 0`).
fn quat_from_up_to_normal(normal: [f64; 3]) -> [f64; 4] {
    let [nx, ny, nz] = normal;
    let x = nz;
    let y = 0.0;
    let z = -nx;
    let w = 1.0 + ny.max(0.0);
    let norm = (x * x + y * y + z * z + w * w).sqrt();
    if norm > 1e-12 && norm.is_finite() {
        [x / norm, y / norm, z / norm, w / norm]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// Rotate a 3D vector by a unit quaternion `[x, y, z, w]`.
pub fn rotate_vec_by_quat(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let [qx, qy, qz, qw] = q;
    let [vx, vy, vz] = v;
    let tx = 2.0 * (qy * vz - qz * vy);
    let ty = 2.0 * (qz * vx - qx * vz);
    let tz = 2.0 * (qx * vy - qy * vx);
    [
        vx + qw * tx + (qy * tz - qz * ty),
        vy + qw * ty + (qz * tx - qx * tz),
        vz + qw * tz + (qx * ty - qy * tx),
    ]
}

/// Compute a slope-conforming subterranean root plate transform for a flora individual
/// at `pos` on terrain with `terrain_normal`.
///
/// The root plate pitches to match `terrain_normal` and sinks vertically by
/// `sin(effective_slope) * root_radius_m + soil_cover_m`, guaranteeing that every
/// point on the top of the root disc (`|r| <= root_radius_m`) lies at or below both
/// the sloped terrain surface `ground_y(x, z)` and `pos[1]`.
pub fn compute_slope_conforming_root_transform(
    pos: [f32; 3],
    terrain_normal: [f32; 3],
    root_radius_m: f32,
    slope_rad: f32,
) -> SlopeRootPlacement {
    compute_slope_conforming_root_transform_with_cover(
        pos,
        terrain_normal,
        root_radius_m,
        slope_rad,
        DEFAULT_ROOT_SOIL_COVER_M as f32,
    )
}

/// Variant of [`compute_slope_conforming_root_transform`] accepting an explicit `soil_cover_m`.
pub fn compute_slope_conforming_root_transform_with_cover(
    pos: [f32; 3],
    terrain_normal: [f32; 3],
    root_radius_m: f32,
    slope_rad: f32,
    soil_cover_m: f32,
) -> SlopeRootPlacement {
    let normal = normalize_upward_normal(terrain_normal);
    let normal_slope = normal[1].clamp(0.0, 1.0).acos();
    let caller_slope = if slope_rad.is_finite() {
        (slope_rad as f64)
            .abs()
            .clamp(0.0, std::f64::consts::FRAC_PI_2 - 1e-4)
    } else {
        0.0
    };
    let eff_slope = caller_slope.max(normal_slope);
    let radius = if root_radius_m.is_finite() {
        (root_radius_m as f64).max(0.0)
    } else {
        0.0
    };
    let cover = if soil_cover_m.is_finite() {
        (soil_cover_m as f64).max(0.0)
    } else {
        DEFAULT_ROOT_SOIL_COVER_M
    };

    let steep_margin = eff_slope.tan().min(1.8) * radius * 0.35;
    let sink_depth_m = eff_slope.sin() * radius + steep_margin + cover;
    let px = if pos[0].is_finite() { pos[0] as f64 } else { 0.0 };
    let py = if pos[1].is_finite() { pos[1] as f64 } else { 0.0 };
    let pz = if pos[2].is_finite() { pos[2] as f64 } else { 0.0 };

    SlopeRootPlacement {
        root_translation: [px, py - sink_depth_m, pz],
        root_rotation: quat_from_up_to_normal(normal),
        sink_depth_m,
        soil_cover_m: cover,
        slope_rad: eff_slope,
        terrain_normal: normal,
    }
}

impl SlopeRootPlacement {
    /// Convert this subterranean root transform into a renderable [`Placement`].
    pub fn to_placement(&self, id: impl Into<String>, scale: [f64; 3]) -> Placement {
        Placement {
            id: id.into(),
            translation: self.root_translation,
            rotation: self.root_rotation,
            scale,
        }
    }
}

/// Lateral root-plate radius from an individual's world scale (metres).
pub fn root_plate_radius_m(scale: [f64; 3]) -> f32 {
    let radial = scale[0].abs().max(scale[2].abs());
    let radius = if radial.is_finite() { radial * 2.4 } else { 2.4 };
    radius.clamp(0.8, 6.0) as f32
}

/// Sit a geotropic trunk on soil `ground_y` without pitching it to the slope.
pub fn snap_trunk_to_soil(trunk: &Placement, ground_y: f64) -> Placement {
    let mut out = trunk.clone();
    out.translation[1] = if ground_y.is_finite() {
        ground_y
    } else {
        trunk.translation[1]
    };
    out
}

/// Pitch and bury a rhizosphere plate so its disc stays under angulating soil.
/// Trunks stay vertical; only the subterranean layer takes the slope.
pub fn bury_rhizosphere_placement(
    trunk: &Placement,
    terrain_normal: [f32; 3],
    slope_rad: f32,
) -> Placement {
    let pos = [
        trunk.translation[0] as f32,
        trunk.translation[1] as f32,
        trunk.translation[2] as f32,
    ];
    let root = compute_slope_conforming_root_transform(
        pos,
        terrain_normal,
        root_plate_radius_m(trunk.scale),
        slope_rad,
    );
    root.to_placement(format!("{}-rhizo", trunk.id), trunk.scale)
}
