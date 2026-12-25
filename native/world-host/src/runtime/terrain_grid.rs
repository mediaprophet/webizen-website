//! Active 128x128 bilinear height grid populated from streamed `.10d` terrain assets.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

struct ActiveTerrainHeightGrid {
    min_x: f64,
    max_x: f64,
    min_z: f64,
    max_z: f64,
    n: usize,
    heights: Vec<f32>,
}

thread_local! {
    static ACTIVE_TERRAIN_GRID: RefCell<Option<ActiveTerrainHeightGrid>> = const { RefCell::new(None) };
}

pub(crate) fn register_terrain_height_grid_from_10d(raw: &[u8]) {
    let Ok(mesh) = qualia_core_db::render::compile_10d::decode_10d_mesh(raw) else {
        return;
    };
    if mesh.positions.len() < 16 {
        return;
    }
    let (mut min_x, mut max_x, mut min_z, mut max_z) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for p in &mesh.positions {
        let x = p[0] as f64;
        let z = p[2] as f64;
        if x.is_finite() && z.is_finite() && p[1].is_finite() {
            if x < min_x {
                min_x = x;
            }
            if x > max_x {
                max_x = x;
            }
            if z < min_z {
                min_z = z;
            }
            if z > max_z {
                max_z = z;
            }
        }
    }
    if !(max_x > min_x + 1.0 && max_z > min_z + 1.0) {
        return;
    }
    const N: usize = 128;
    let mut heights = vec![f32::NEG_INFINITY; N * N];
    let inv_w = (N - 1) as f64 / (max_x - min_x);
    let inv_d = (N - 1) as f64 / (max_z - min_z);
    for p in &mesh.positions {
        if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
            continue;
        }
        let ix =
            (((p[0] as f64 - min_x) * inv_w).round() as isize).clamp(0, (N - 1) as isize) as usize;
        let iz =
            (((p[2] as f64 - min_z) * inv_d).round() as isize).clamp(0, (N - 1) as isize) as usize;
        let cell = &mut heights[iz * N + ix];
        if p[1] > *cell {
            *cell = p[1];
        }
    }
    for pass in 0..2 {
        let prev = heights.clone();
        for iz in 0..N {
            for ix in 0..N {
                if prev[iz * N + ix].is_finite() {
                    continue;
                }
                let mut best = f32::NEG_INFINITY;
                for dz in -1isize..=1 {
                    for dx in -1isize..=1 {
                        let nx = ix as isize + dx;
                        let nz = iz as isize + dz;
                        if nx >= 0 && nx < N as isize && nz >= 0 && nz < N as isize {
                            let v = prev[nz as usize * N + nx as usize];
                            if v > best {
                                best = v;
                            }
                        }
                    }
                }
                if best.is_finite() {
                    heights[iz * N + ix] = best;
                } else if pass == 1 {
                    heights[iz * N + ix] = 2.0;
                }
            }
        }
    }
    ACTIVE_TERRAIN_GRID.with(|g| {
        *g.borrow_mut() = Some(ActiveTerrainHeightGrid {
            min_x,
            max_x,
            min_z,
            max_z,
            n: N,
            heights,
        });
    });
}

pub(crate) fn sample_active_terrain_height(x: f64, z: f64) -> Option<f64> {
    ACTIVE_TERRAIN_GRID.with(|g| {
        let borrow = g.borrow();
        let grid = borrow.as_ref()?;
        let u = ((x - grid.min_x) / (grid.max_x - grid.min_x) * (grid.n - 1) as f64)
            .clamp(0.0, (grid.n - 1) as f64 - 0.0001);
        let v = ((z - grid.min_z) / (grid.max_z - grid.min_z) * (grid.n - 1) as f64)
            .clamp(0.0, (grid.n - 1) as f64 - 0.0001);
        let ix = u as usize;
        let iz = v as usize;
        let fx = u - ix as f64;
        let fz = v - iz as f64;
        let n = grid.n;
        let h00 = grid.heights[iz * n + ix] as f64;
        let h10 = grid.heights[iz * n + ix + 1] as f64;
        let h01 = grid.heights[(iz + 1) * n + ix] as f64;
        let h11 = grid.heights[(iz + 1) * n + ix + 1] as f64;
        Some(
            h00 * (1.0 - fx) * (1.0 - fz)
                + h10 * fx * (1.0 - fz)
                + h01 * (1.0 - fx) * fz
                + h11 * fx * fz,
        )
    })
}

pub(super) fn live_terrain_or_catchment_ground_at(x: f64, z: f64) -> f64 {
    let custom = ACTIVE_TERRAIN_GRID.with(|g| {
        let borrow = g.borrow();
        let grid = borrow.as_ref()?;
        let u = ((x - grid.min_x) / (grid.max_x - grid.min_x) * (grid.n - 1) as f64)
            .clamp(0.0, (grid.n - 1) as f64 - 0.0001);
        let v = ((z - grid.min_z) / (grid.max_z - grid.min_z) * (grid.n - 1) as f64)
            .clamp(0.0, (grid.n - 1) as f64 - 0.0001);
        let ix = u as usize;
        let iz = v as usize;
        let n = grid.n;
        let h00 = grid.heights[iz * n + ix] as f64;
        let h10 = grid.heights[iz * n + ix + 1] as f64;
        let h01 = grid.heights[(iz + 1) * n + ix] as f64;
        let h11 = grid.heights[(iz + 1) * n + ix + 1] as f64;
        Some(h00.max(h10).max(h01).max(h11))
    });
    custom.unwrap_or_else(|| play::live_camera_ground_at(x, z))
}
