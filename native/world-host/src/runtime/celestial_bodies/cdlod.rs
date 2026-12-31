// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! True-scale planetary cubed-sphere CDLOD (R = 6,371,010 m, zero polar pinch), Rayleigh/Mie
//! atmosphere scattering limb (`MESH_EARTH_ATMOSPHERE`), exact limb horizon geometry, and
//! WebGPU Reverse-Z Infinite `Depth32Float` perspective projection.

use super::ephemeris::EARTH_MEAN_RADIUS_M;

/// WGS84 polar flattening (`1 / 298.257223563`).
pub const WGS84_FLATTENING: f64 = 1.0 / 298.257_223_563;
/// Outer top-of-atmosphere shell radius (`6,371,010 m + 100 km` Kármán boundary).
pub const ATMOSPHERE_TOP_RADIUS_M: f64 = EARTH_MEAN_RADIUS_M + 100_000.0;
/// Physical Rayleigh scale height in metres.
pub const ATMOSPHERE_SCALE_HEIGHT_RAYLEIGH_M: f64 = 8_000.0;
/// Physical Mie aerosol scale height in metres.
pub const ATMOSPHERE_SCALE_HEIGHT_MIE_M: f64 = 1_200.0;
/// Maximum CDLOD quadtree subdivision level (level 14 ~ 600 m patch edge at ground).
pub const CDLOD_MAX_LEVEL: u8 = 14;

/// Six faces of the cubed-sphere planetary manifold (zero polar singularity / zero polar pinch).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CubeFace {
    PosX,
    NegX,
    PosY,
    NegY,
    PosZ,
    NegZ,
}

impl CubeFace {
    pub const ALL: [Self; 6] = [
        Self::PosX, Self::NegX, Self::PosY, Self::NegY, Self::PosZ, Self::NegZ,
    ];

    /// Maps face-local coordinates `(u, v)` in `[-1, 1]^2` onto a unit cube surface point.
    #[inline]
    pub fn cube_point(self, u: f64, v: f64) -> [f64; 3] {
        match self {
            Self::PosX => [1.0, v, -u],
            Self::NegX => [-1.0, v, u],
            Self::PosY => [u, 1.0, -v],
            Self::NegY => [u, -1.0, v],
            Self::PosZ => [u, v, 1.0],
            Self::NegZ => [-u, v, -1.0],
        }
    }
}

/// Maps a point on `[-1, 1]^3` cube surface onto the unit sphere using the exact analytic
/// spherified-cube projection (area distortion < 1.4x globally, zero polar pinch at +/-Y poles).
#[inline]
pub fn spherify_cube_point(p: [f64; 3]) -> [f64; 3] {
    let x2 = p[0] * p[0];
    let y2 = p[1] * p[1];
    let z2 = p[2] * p[2];
    let sx = p[0] * (1.0 - y2 * 0.5 - z2 * 0.5 + (y2 * z2) / 3.0).max(0.0).sqrt();
    let sy = p[1] * (1.0 - z2 * 0.5 - x2 * 0.5 + (z2 * x2) / 3.0).max(0.0).sqrt();
    let sz = p[2] * (1.0 - x2 * 0.5 - y2 * 0.5 + (x2 * y2) / 3.0).max(0.0).sqrt();
    let len = (sx * sx + sy * sy + sz * sz).sqrt().max(1.0e-12);
    [sx / len, sy / len, sz / len]
}

/// Quadtree patch address on one of the six cubed-sphere faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CdlodPatchKey {
    pub face: CubeFace,
    pub level: u8,
    pub x: u32,
    pub y: u32,
}

impl CdlodPatchKey {
    pub fn center_unit(self) -> [f64; 3] {
        let n = (1_u32 << self.level) as f64;
        let u = 2.0 * ((self.x as f64 + 0.5) / n) - 1.0;
        let v = 2.0 * ((self.y as f64 + 0.5) / n) - 1.0;
        spherify_cube_point(self.face.cube_point(u, v))
    }

    pub fn edge_length_m(self, radius_m: f64) -> f64 {
        let n = (1_u32 << self.level) as f64;
        (core::f64::consts::FRAC_PI_2 * radius_m.max(1.0)) / n
    }

    pub fn children(self) -> [Self; 4] {
        let nl = self.level + 1;
        let bx = self.x * 2;
        let by = self.y * 2;
        [
            Self { face: self.face, level: nl, x: bx, y: by },
            Self { face: self.face, level: nl, x: bx + 1, y: by },
            Self { face: self.face, level: nl, x: bx, y: by + 1 },
            Self { face: self.face, level: nl, x: bx + 1, y: by + 1 },
        ]
    }
}

/// Continuous monotonically non-increasing CDLOD base level for camera altitude above mean radius.
/// Transitions smoothly across `0 m -> 10 km -> 38.2 km -> 400 km -> 384,400 km` without swapping.
pub fn select_cdlod_level(altitude_m: f64) -> u8 {
    if !altitude_m.is_finite() || altitude_m <= 1_000.0 {
        return CDLOD_MAX_LEVEL;
    }
    let octaves = (altitude_m / 1_000.0).log2().floor().max(0.0) as u8;
    CDLOD_MAX_LEVEL.saturating_sub(octaves)
}

/// Projected screen-space geometric chord error (pixels) of a cubed-sphere patch at `camera_rel_ecef_m`.
pub fn cdlod_patch_screen_error_px(
    key: CdlodPatchKey,
    camera_rel_ecef_m: [f64; 3],
    radius_m: f64,
    viewport_h_px: f64,
    fov_y_rad: f64,
) -> f64 {
    let center_u = key.center_unit();
    let cx = center_u[0] * radius_m;
    let cy = center_u[1] * radius_m;
    let cz = center_u[2] * radius_m;
    let dx = camera_rel_ecef_m[0] - cx;
    let dy = camera_rel_ecef_m[1] - cy;
    let dz = camera_rel_ecef_m[2] - cz;
    let dist = (dx * dx + dy * dy + dz * dz).sqrt().max(1.0);
    let edge = key.edge_length_m(radius_m);
    let sagitta = (edge * edge) / (8.0 * radius_m.max(1.0));
    let chord_err = sagitta.max(edge * 0.01);
    let k = (viewport_h_px.max(1.0) * 0.5) / (fov_y_rad.clamp(0.05, 2.8) * 0.5).tan();
    (chord_err / dist) * k
}

/// Selects horizon-culled visible cubed-sphere CDLOD patches using geometric screen-space error.
pub fn select_visible_cdlod_patches(
    camera_rel_ecef_m: [f64; 3],
    radius_m: f64,
    viewport_h_px: f64,
    fov_y_rad: f64,
    max_error_px: f64,
    max_level: u8,
) -> Vec<CdlodPatchKey> {
    let r = radius_m.max(1.0);
    let cam_dist = (camera_rel_ecef_m[0].powi(2)
        + camera_rel_ecef_m[1].powi(2)
        + camera_rel_ecef_m[2].powi(2))
    .sqrt();
    let cam_dir = if cam_dist > 1.0e-6 {
        [camera_rel_ecef_m[0] / cam_dist, camera_rel_ecef_m[1] / cam_dist, camera_rel_ecef_m[2] / cam_dist]
    } else {
        [0.0, 1.0, 0.0]
    };
    let horizon_cos = if cam_dist > r { r / cam_dist } else { -1.0 };
    let cap_level = max_level.min(CDLOD_MAX_LEVEL);
    let err_thresh = max_error_px.max(0.25);

    let mut stack: Vec<CdlodPatchKey> = CubeFace::ALL
        .iter()
        .map(|&face| CdlodPatchKey { face, level: 0, x: 0, y: 0 })
        .collect();
    let mut visible = Vec::new();
    const MAX_PATCHES: usize = 1024;
    while let Some(key) = stack.pop() {
        let cu = key.center_unit();
        let dot = cu[0] * cam_dir[0] + cu[1] * cam_dir[1] + cu[2] * cam_dir[2];
        // Conservative angular half-radius margin prevents culling horizon-straddling patches.
        let half_ang = ((core::f64::consts::FRAC_PI_4 * 1.45) / (1_u32 << key.level) as f64).min(1.57);
        let cos_margin = (dot.clamp(-1.0, 1.0).acos() - half_ang).max(0.0).cos();
        if key.level > 0 && cam_dist > r && cos_margin < horizon_cos - 0.02 {
            continue;
        }
        let err = cdlod_patch_screen_error_px(key, camera_rel_ecef_m, r, viewport_h_px, fov_y_rad);
        if key.level < cap_level && err > err_thresh && visible.len() + stack.len() + 4 < MAX_PATCHES {
            stack.extend_from_slice(&key.children());
        } else {
            visible.push(key);
        }
    }
    visible
}

/// Analytical cold-boot cubed-sphere planetary mesh or patch (zero polar pinch, watertight normals).
#[derive(Clone, Debug, PartialEq)]
pub struct ColdBootGlobeMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// Generates one cubed-sphere CDLOD patch on an ellipsoid of equatorial `radius_m` and `flattening`.
pub fn synthesize_cubed_sphere_patch_mesh(
    key: CdlodPatchKey,
    grid_n: u32,
    radius_m: f64,
    flattening: f64,
) -> ColdBootGlobeMesh {
    let segs = grid_n.clamp(2, 64);
    let r_eq = radius_m.max(1.0e-4);
    let r_pol = r_eq * (1.0 - flattening.clamp(0.0, 0.5));
    let patches = (1_u32 << key.level) as f64;
    let u0 = 2.0 * (key.x as f64 / patches) - 1.0;
    let u1 = 2.0 * ((key.x + 1) as f64 / patches) - 1.0;
    let v0 = 2.0 * (key.y as f64 / patches) - 1.0;
    let v1 = 2.0 * ((key.y + 1) as f64 / patches) - 1.0;

    let v_count = ((segs + 1) * (segs + 1)) as usize;
    let mut positions = Vec::with_capacity(v_count);
    let mut normals = Vec::with_capacity(v_count);
    let mut uvs = Vec::with_capacity(v_count);
    for iy in 0..=segs {
        let ty = iy as f64 / segs as f64;
        let v = v0 + (v1 - v0) * ty;
        for ix in 0..=segs {
            let tx = ix as f64 / segs as f64;
            let u = u0 + (u1 - u0) * tx;
            let s = spherify_cube_point(key.face.cube_point(u, v));
            let px = r_eq * s[0];
            let py = r_pol * s[1];
            let pz = r_eq * s[2];
            let nx = s[0] / r_eq;
            let ny = s[1] / r_pol.max(1.0e-4);
            let nz = s[2] / r_eq;
            let nlen = (nx * nx + ny * ny + nz * nz).sqrt().max(1.0e-12);
            positions.push([px as f32, py as f32, pz as f32]);
            normals.push([(nx / nlen) as f32, (ny / nlen) as f32, (nz / nlen) as f32]);
            uvs.push([tx as f32, ty as f32]);
        }
    }
    let stride = segs + 1;
    let mut indices = Vec::with_capacity((segs * segs * 6) as usize);
    for iy in 0..segs {
        for ix in 0..segs {
            let i0 = iy * stride + ix;
            indices.extend_from_slice(&[i0, i0 + stride, i0 + 1, i0 + 1, i0 + stride, i0 + stride + 1]);
        }
    }
    ColdBootGlobeMesh { positions, normals, uvs, indices }
}

/// Closed 6-face cubed-sphere globe mesh at `radius` with WGS84 `flattening` and zero polar pinch.
pub fn synthesize_cubed_sphere_globe_mesh(
    face_grid_n: u32,
    radius: f32,
    flattening: f32,
) -> ColdBootGlobeMesh {
    let segs = face_grid_n.clamp(2, 48);
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    for &face in &CubeFace::ALL {
        let base = positions.len() as u32;
        let patch = synthesize_cubed_sphere_patch_mesh(
            CdlodPatchKey { face, level: 0, x: 0, y: 0 },
            segs,
            radius as f64,
            flattening as f64,
        );
        positions.extend(patch.positions);
        normals.extend(patch.normals);
        uvs.extend(patch.uvs);
        indices.extend(patch.indices.into_iter().map(|i| i + base));
    }
    ColdBootGlobeMesh { positions, normals, uvs, indices }
}

/// Exact geometric horizon and limb angular diameter from altitude `h` above radius `R`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarthLimbGeometry {
    pub radius_m: f64,
    pub altitude_m: f64,
    pub center_distance_m: f64,
    pub horizon_distance_m: f64,
    pub horizon_dip_deg: f64,
    pub angular_diameter_deg: f64,
}

/// Computes exact planetary limb geometry (`horizon_dip = acos(R/(R+h))`,
/// `angular_diameter = 2 * asin(R/(R+h)) = 180 - 2 * horizon_dip`, at 38.2 km = `167.4826°`).
pub fn compute_earth_limb_geometry(radius_m: f64, altitude_m: f64) -> EarthLimbGeometry {
    let r = radius_m.max(1.0);
    let h = altitude_m.max(0.0);
    let d = r + h;
    let ratio = (r / d).clamp(0.0, 1.0);
    let dip_deg = ratio.acos().to_degrees();
    let ang_diam_deg = 2.0 * ratio.asin().to_degrees();
    let horizon_distance_m = (d * d - r * r).max(0.0).sqrt();
    EarthLimbGeometry {
        radius_m: r,
        altitude_m: h,
        center_distance_m: d,
        horizon_distance_m,
        horizon_dip_deg: dip_deg,
        angular_diameter_deg: ang_diam_deg,
    }
}

/// Physical Nishita/Bruneton Rayleigh + Mie atmospheric scattering parameters for `MESH_EARTH_ATMOSPHERE`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtmosphereLimbParams {
    pub planet_radius_m: f64,
    pub atmosphere_radius_m: f64,
    pub rayleigh_beta_rgb: [f32; 3],
    pub rayleigh_scale_height_m: f64,
    pub mie_beta: f32,
    pub mie_scale_height_m: f64,
    pub mie_g: f32,
    pub solar_intensity: f32,
}

pub const fn earth_atmosphere_limb_params() -> AtmosphereLimbParams {
    AtmosphereLimbParams {
        planet_radius_m: EARTH_MEAN_RADIUS_M,
        atmosphere_radius_m: ATMOSPHERE_TOP_RADIUS_M,
        rayleigh_beta_rgb: [5.8e-6, 13.5e-6, 33.1e-6],
        rayleigh_scale_height_m: ATMOSPHERE_SCALE_HEIGHT_RAYLEIGH_M,
        mie_beta: 2.1e-5,
        mie_scale_height_m: ATMOSPHERE_SCALE_HEIGHT_MIE_M,
        mie_g: 0.758,
        solar_intensity: 20.0,
    }
}

/// Evaluates single-scattered Rayleigh + Henyey-Greenstein Mie limb radiance (linear RGB).
pub fn evaluate_atmosphere_limb_transmittance_rgb(
    view_altitude_m: f64,
    zenith_cos: f64,
    sun_cos: f64,
    params: &AtmosphereLimbParams,
) -> [f32; 3] {
    if !view_altitude_m.is_finite() || !zenith_cos.is_finite() || !sun_cos.is_finite() {
        return [0.0; 3];
    }
    let h = view_altitude_m.max(0.0);
    let mu = sun_cos.clamp(-1.0, 1.0);
    let airmass = 1.0 / (zenith_cos.clamp(0.0, 1.0).max(0.08));
    let rho_r = (-h / params.rayleigh_scale_height_m.max(1.0)).exp();
    let rho_m = (-h / params.mie_scale_height_m.max(1.0)).exp();
    let path_r = params.rayleigh_scale_height_m * rho_r * airmass;
    let path_m = params.mie_scale_height_m * rho_m * airmass;
    let p_r = (3.0 / (16.0 * core::f32::consts::PI)) * (1.0 + (mu as f32) * (mu as f32));
    let g = params.mie_g.clamp(-0.95, 0.95);
    let p_m = (1.0 - g * g)
        / (4.0 * core::f32::consts::PI * (1.0 + g * g - 2.0 * g * mu as f32).max(1.0e-4).powf(1.5));
    let tau_m = (params.mie_beta as f64 * path_m).min(12.0);
    let mut rgb = [0.0_f32; 3];
    for i in 0..3 {
        let tau_r = (params.rayleigh_beta_rgb[i] as f64 * path_r).min(12.0);
        let scatter_r = params.rayleigh_beta_rgb[i] * (path_r as f32) * p_r;
        let scatter_m = params.mie_beta * (path_m as f32) * p_m;
        rgb[i] = params.solar_intensity * (scatter_r + scatter_m) * (-(tau_r + tau_m)).exp() as f32;
    }
    rgb
}

/// WebGPU `[0, 1]` **Reverse-Z Infinite `Depth32Float`** perspective matrix (column-major).
/// Maps `z_view = -near_m -> 1.0` and `z_view -> -infinity -> 0.0`.
pub fn reverse_z_infinite_perspective(fov_y_rad: f64, aspect: f64, near_m: f64) -> [[f64; 4]; 4] {
    let f = 1.0 / (fov_y_rad.clamp(0.05, 2.8) * 0.5).tan();
    let a = aspect.max(1.0e-3);
    let n = near_m.max(1.0e-4);
    [
        [f / a, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, 0.0, -1.0],
        [0.0, 0.0, n, 0.0],
    ]
}

/// Exact Reverse-Z Infinite `Depth32Float` normalized depth at view distance `distance_m` (`near / d`).
#[inline]
pub fn reverse_z_depth_at_distance(near_m: f64, distance_m: f64) -> f64 {
    if !near_m.is_finite() || !distance_m.is_finite() || near_m <= 0.0 || distance_m <= 0.0 {
        return 0.0;
    }
    (near_m / distance_m).clamp(0.0, 1.0)
}
