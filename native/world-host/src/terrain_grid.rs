//! Platform-neutral live resident `.10d` terrain sampler backed by exact triangle-barycentric
//! `TerrainTriMesh` with a compact 128x128 bilinear fallback for triangle-free point clouds.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[path = "runtime/terrain_bvh.rs"]
mod terrain_bvh;

use std::cell::RefCell;
use terrain_bvh::{compute_mesh_key, TerrainTriMesh};

struct ActiveTerrainFallbackGrid {
    mesh_key: u64,
    min_x: f64,
    max_x: f64,
    min_z: f64,
    max_z: f64,
    n: usize,
    heights: Vec<f32>,
}

enum ActiveTerrainSource {
    Exact(TerrainTriMesh),
    Fallback(ActiveTerrainFallbackGrid),
}

thread_local! {
    static ACTIVE_TERRAIN: RefCell<Option<ActiveTerrainSource>> = const { RefCell::new(None) };
}

#[cfg(any(target_arch = "wasm32", test))]
#[allow(dead_code)]
pub(crate) fn register_terrain_height_grid_from_10d(raw: &[u8]) {
    let key = compute_mesh_key(raw);
    let already_loaded = ACTIVE_TERRAIN.with(|slot| match slot.borrow().as_ref() {
        Some(ActiveTerrainSource::Exact(m)) => m.mesh_key() == key,
        Some(ActiveTerrainSource::Fallback(g)) => g.mesh_key == key,
        None => false,
    });
    if already_loaded {
        return;
    }
    let Ok(mesh) = qualia_core_db::render::compile_10d::decode_10d_mesh(raw) else {
        return;
    };
    if mesh.positions.len() < 3 {
        return;
    }
    if let Some(exact) = TerrainTriMesh::build(key, mesh.positions.clone(), mesh.triangles) {
        ACTIVE_TERRAIN.with(|slot| {
            *slot.borrow_mut() = Some(ActiveTerrainSource::Exact(exact));
        });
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
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_z = min_z.min(z);
            max_z = max_z.max(z);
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
    ACTIVE_TERRAIN.with(|slot| {
        *slot.borrow_mut() = Some(ActiveTerrainSource::Fallback(ActiveTerrainFallbackGrid {
            mesh_key: key,
            min_x,
            max_x,
            min_z,
            max_z,
            n: N,
            heights,
        }));
    });
}

#[cfg(any(target_arch = "wasm32", test))]
#[allow(dead_code)]
pub(crate) fn clear_active_terrain() {
    ACTIVE_TERRAIN.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

#[cfg(test)]
pub(crate) fn clear_active_terrain_for_test() {
    clear_active_terrain();
}

#[cfg(test)]
pub(crate) fn register_test_terrain_mesh(positions: Vec<[f32; 3]>, triangles: Vec<[u32; 3]>) {
    if let Some(exact) = TerrainTriMesh::build(0x5445_5354, positions, triangles) {
        ACTIVE_TERRAIN.with(|slot| {
            *slot.borrow_mut() = Some(ActiveTerrainSource::Exact(exact));
        });
    }
}

fn sample_fallback_bilinear(grid: &ActiveTerrainFallbackGrid, x: f64, z: f64) -> Option<f64> {
    if x < grid.min_x || x > grid.max_x || z < grid.min_z || z > grid.max_z {
        return None;
    }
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
}

pub(crate) fn sample_active_terrain_surface(x: f64, z: f64) -> Option<(f64, [f32; 3])> {
    ACTIVE_TERRAIN.with(|slot| match slot.borrow().as_ref()? {
        ActiveTerrainSource::Exact(mesh) => mesh.sample_exact_surface(x, z),
        ActiveTerrainSource::Fallback(grid) => {
            let h = sample_fallback_bilinear(grid, x, z)?;
            const EPS: f64 = 0.5;
            let hl = sample_fallback_bilinear(grid, x - EPS, z).unwrap_or(h);
            let hr = sample_fallback_bilinear(grid, x + EPS, z).unwrap_or(h);
            let hd = sample_fallback_bilinear(grid, x, z - EPS).unwrap_or(h);
            let hu = sample_fallback_bilinear(grid, x, z + EPS).unwrap_or(h);
            let nx = -(hr - hl) / (2.0 * EPS);
            let nz = -(hu - hd) / (2.0 * EPS);
            let len = (nx * nx + 1.0 + nz * nz).sqrt().max(1e-9);
            Some((h, [(nx / len) as f32, (1.0 / len) as f32, (nz / len) as f32]))
        }
    })
}

pub(crate) fn sample_active_terrain_height(x: f64, z: f64) -> Option<f64> {
    sample_active_terrain_surface(x, z).map(|(h, _)| h)
}

pub(crate) fn live_terrain_normal_at(x: f64, z: f64) -> Option<[f32; 3]> {
    sample_active_terrain_surface(x, z).map(|(_, n)| n)
}

#[allow(dead_code)]
pub(crate) fn raycast_live_terrain(a: [f64; 3], b: [f64; 3]) -> Option<(f64, [f32; 3])> {
    ACTIVE_TERRAIN.with(|slot| match slot.borrow().as_ref()? {
        ActiveTerrainSource::Exact(mesh) => mesh.raycast_segment(a, b),
        ActiveTerrainSource::Fallback(_) => None,
    })
}
