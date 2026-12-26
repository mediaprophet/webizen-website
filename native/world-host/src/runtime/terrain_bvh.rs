//! Exact triangle-barycentric terrain sampler and 2D DDA segment raycaster backed by a
//! compressed 64x64 spatial bucket index built directly from resident `.10d` mesh triangles.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

const BUCKETS: usize = 64;

pub(crate) struct TerrainTriMesh {
    mesh_key: u64,
    min_x: f64,
    max_x: f64,
    min_z: f64,
    max_z: f64,
    inv_cell_x: f64,
    inv_cell_z: f64,
    positions: Vec<[f32; 3]>,
    indices: Vec<[u32; 3]>,
    cell_offsets: Vec<u32>,
    tri_indices: Vec<u32>,
}

#[inline]
pub(crate) fn compute_mesh_key(raw: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ (raw.len() as u64);
    let step = (raw.len() / 256).max(1);
    let mut i = 0usize;
    while i < raw.len() {
        h ^= u64::from(raw[i]);
        h = h.wrapping_mul(0x0100_0000_01b3);
        i += step;
    }
    if let Some(&last) = raw.last() {
        h ^= u64::from(last);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

impl TerrainTriMesh {
    #[inline]
    pub(crate) fn mesh_key(&self) -> u64 {
        self.mesh_key
    }

    pub(crate) fn build(mesh_key: u64, positions: Vec<[f32; 3]>, indices: Vec<[u32; 3]>) -> Option<Self> {
        if positions.len() < 3 || indices.is_empty() {
            return None;
        }
        let (mut min_x, mut max_x, mut min_z, mut max_z) = (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        );
        for p in &positions {
            let x = p[0] as f64;
            let y = p[1] as f64;
            let z = p[2] as f64;
            if x.is_finite() && y.is_finite() && z.is_finite() {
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
        if !(max_x > min_x + 0.5 && max_z > min_z + 0.5) {
            return None;
        }
        let span_x = (max_x - min_x).max(1e-3);
        let span_z = (max_z - min_z).max(1e-3);
        let inv_cell_x = (BUCKETS as f64) / span_x;
        let inv_cell_z = (BUCKETS as f64) / span_z;
        let n_cells = BUCKETS * BUCKETS;
        let mut counts = vec![0u32; n_cells];

        let p_len = positions.len();
        for (ti, tri) in indices.iter().enumerate() {
            let _ = ti;
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if i0 >= p_len || i1 >= p_len || i2 >= p_len {
                continue;
            }
            let (p0, p1, p2) = (positions[i0], positions[i1], positions[i2]);
            if !tri_finite(p0, p1, p2) {
                continue;
            }
            let (cx0, cx1, cz0, cz1) =
                tri_cell_range(p0, p1, p2, min_x, min_z, inv_cell_x, inv_cell_z);
            for cz in cz0..=cz1 {
                let row = cz * BUCKETS;
                for cx in cx0..=cx1 {
                    counts[row + cx] = counts[row + cx].saturating_add(1);
                }
            }
        }

        let mut cell_offsets = vec![0u32; n_cells + 1];
        let mut running = 0u32;
        for c in 0..n_cells {
            cell_offsets[c] = running;
            running = running.saturating_add(counts[c]);
        }
        cell_offsets[n_cells] = running;

        let mut cursor = cell_offsets[..n_cells].to_vec();
        let mut tri_indices = vec![0u32; running as usize];
        for (ti, tri) in indices.iter().enumerate() {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if i0 >= p_len || i1 >= p_len || i2 >= p_len {
                continue;
            }
            let (p0, p1, p2) = (positions[i0], positions[i1], positions[i2]);
            if !tri_finite(p0, p1, p2) {
                continue;
            }
            let (cx0, cx1, cz0, cz1) =
                tri_cell_range(p0, p1, p2, min_x, min_z, inv_cell_x, inv_cell_z);
            for cz in cz0..=cz1 {
                let row = cz * BUCKETS;
                for cx in cx0..=cx1 {
                    let slot = cursor[row + cx] as usize;
                    if slot < tri_indices.len() {
                        tri_indices[slot] = ti as u32;
                        cursor[row + cx] = cursor[row + cx].saturating_add(1);
                    }
                }
            }
        }

        Some(Self {
            mesh_key,
            min_x,
            max_x,
            min_z,
            max_z,
            inv_cell_x,
            inv_cell_z,
            positions,
            indices,
            cell_offsets,
            tri_indices,
        })
    }

    #[inline]
    pub(crate) fn contains_xz(&self, x: f64, z: f64) -> bool {
        x >= self.min_x && x <= self.max_x && z >= self.min_z && z <= self.max_z
    }

    /// Exact barycentric surface sample at `(x, z)` returning `(highest_y, unit_up_normal)`.
    /// Zero heap allocations.
    pub(crate) fn sample_exact_surface(&self, x: f64, z: f64) -> Option<(f64, [f32; 3])> {
        if !x.is_finite() || !z.is_finite() || !self.contains_xz(x, z) {
            return None;
        }
        let cx = (((x - self.min_x) * self.inv_cell_x).floor() as isize)
            .clamp(0, (BUCKETS - 1) as isize) as usize;
        let cz = (((z - self.min_z) * self.inv_cell_z).floor() as isize)
            .clamp(0, (BUCKETS - 1) as isize) as usize;
        let cell = cz * BUCKETS + cx;
        let start = self.cell_offsets[cell] as usize;
        let end = self.cell_offsets[cell + 1] as usize;

        let mut best_y = f64::NEG_INFINITY;
        let mut best_n = [0.0_f32, 1.0_f32, 0.0_f32];
        for &tri_idx in &self.tri_indices[start..end] {
            let tri = self.indices[tri_idx as usize];
            let p0 = self.positions[tri[0] as usize];
            let p1 = self.positions[tri[1] as usize];
            let p2 = self.positions[tri[2] as usize];
            if let Some((y, n)) = eval_tri_vertical(x, z, p0, p1, p2) {
                if y > best_y {
                    best_y = y;
                    best_n = n;
                }
            }
        }
        best_y.is_finite().then_some((best_y, best_n))
    }

    /// Zero-heap 2D DDA grid traversal with Möller–Trumbore triangle intersection for segment `a -> b`.
    /// Returns earliest `(t in [0, 1], upward_unit_normal)`.
    pub(crate) fn raycast_segment(&self, a: [f64; 3], b: [f64; 3]) -> Option<(f64, [f32; 3])> {
        let dir = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let seg_len_sq = dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2];
        if !seg_len_sq.is_finite() || seg_len_sq < 1e-10 {
            return None;
        }
        let min_sx = a[0].min(b[0]);
        let max_sx = a[0].max(b[0]);
        let min_sz = a[2].min(b[2]);
        let max_sz = a[2].max(b[2]);
        if max_sx < self.min_x || min_sx > self.max_x || max_sz < self.min_z || min_sz > self.max_z {
            return None;
        }
        let cell_w = (self.max_x - self.min_x) / (BUCKETS as f64);
        let cell_d = (self.max_z - self.min_z) / (BUCKETS as f64);
        let mut cx = (((a[0].clamp(self.min_x, self.max_x) - self.min_x) * self.inv_cell_x)
            .floor() as isize)
            .clamp(0, (BUCKETS - 1) as isize);
        let mut cz = (((a[2].clamp(self.min_z, self.max_z) - self.min_z) * self.inv_cell_z)
            .floor() as isize)
            .clamp(0, (BUCKETS - 1) as isize);
        let end_cx = (((b[0].clamp(self.min_x, self.max_x) - self.min_x) * self.inv_cell_x)
            .floor() as isize)
            .clamp(0, (BUCKETS - 1) as isize);
        let end_cz = (((b[2].clamp(self.min_z, self.max_z) - self.min_z) * self.inv_cell_z)
            .floor() as isize)
            .clamp(0, (BUCKETS - 1) as isize);

        let step_x = if dir[0] > 1e-9 {
            1isize
        } else if dir[0] < -1e-9 {
            -1isize
        } else {
            0isize
        };
        let step_z = if dir[2] > 1e-9 {
            1isize
        } else if dir[2] < -1e-9 {
            -1isize
        } else {
            0isize
        };
        let t_delta_x = if step_x != 0 {
            (cell_w / dir[0].abs()).max(1e-9)
        } else {
            f64::INFINITY
        };
        let t_delta_z = if step_z != 0 {
            (cell_d / dir[2].abs()).max(1e-9)
        } else {
            f64::INFINITY
        };
        let mut t_max_x = if step_x > 0 {
            let next_x = self.min_x + ((cx + 1) as f64) * cell_w;
            (next_x - a[0]) / dir[0]
        } else if step_x < 0 {
            let next_x = self.min_x + (cx as f64) * cell_w;
            (next_x - a[0]) / dir[0]
        } else {
            f64::INFINITY
        };
        let mut t_max_z = if step_z > 0 {
            let next_z = self.min_z + ((cz + 1) as f64) * cell_d;
            (next_z - a[2]) / dir[2]
        } else if step_z < 0 {
            let next_z = self.min_z + (cz as f64) * cell_d;
            (next_z - a[2]) / dir[2]
        } else {
            f64::INFINITY
        };

        let mut best_t = f64::INFINITY;
        let mut best_n = [0.0_f32, 1.0_f32, 0.0_f32];
        for _ in 0..(BUCKETS * 2 + 4) {
            let cell = (cz as usize) * BUCKETS + (cx as usize);
            let start = self.cell_offsets[cell] as usize;
            let end = self.cell_offsets[cell + 1] as usize;
            for &tri_idx in &self.tri_indices[start..end] {
                let tri = self.indices[tri_idx as usize];
                let p0 = self.positions[tri[0] as usize];
                let p1 = self.positions[tri[1] as usize];
                let p2 = self.positions[tri[2] as usize];
                if let Some((t, n)) = moller_trumbore_segment(a, dir, p0, p1, p2) {
                    if t < best_t {
                        best_t = t;
                        best_n = n;
                    }
                }
            }
            if best_t <= t_max_x.min(t_max_z) || (cx == end_cx && cz == end_cz) {
                break;
            }
            if t_max_x < t_max_z {
                if t_max_x > 1.0 {
                    break;
                }
                cx += step_x;
                t_max_x += t_delta_x;
            } else {
                if t_max_z > 1.0 {
                    break;
                }
                cz += step_z;
                t_max_z += t_delta_z;
            }
            if cx < 0 || cx >= BUCKETS as isize || cz < 0 || cz >= BUCKETS as isize {
                break;
            }
        }
        (best_t.is_finite() && (0.0..=1.0).contains(&best_t)).then_some((best_t, best_n))
    }
}

#[inline]
fn tri_finite(p0: [f32; 3], p1: [f32; 3], p2: [f32; 3]) -> bool {
    p0[0].is_finite()
        && p0[1].is_finite()
        && p0[2].is_finite()
        && p1[0].is_finite()
        && p1[1].is_finite()
        && p1[2].is_finite()
        && p2[0].is_finite()
        && p2[1].is_finite()
        && p2[2].is_finite()
}

#[inline]
fn tri_cell_range(
    p0: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
    min_x: f64,
    min_z: f64,
    inv_cell_x: f64,
    inv_cell_z: f64,
) -> (usize, usize, usize, usize) {
    let tx0 = (p0[0] as f64).min(p1[0] as f64).min(p2[0] as f64);
    let tx1 = (p0[0] as f64).max(p1[0] as f64).max(p2[0] as f64);
    let tz0 = (p0[2] as f64).min(p1[2] as f64).min(p2[2] as f64);
    let tz1 = (p0[2] as f64).max(p1[2] as f64).max(p2[2] as f64);
    let hi = (BUCKETS - 1) as isize;
    let cx0 = (((tx0 - min_x) * inv_cell_x).floor() as isize).clamp(0, hi) as usize;
    let cx1 = (((tx1 - min_x) * inv_cell_x).floor() as isize).clamp(0, hi) as usize;
    let cz0 = (((tz0 - min_z) * inv_cell_z).floor() as isize).clamp(0, hi) as usize;
    let cz1 = (((tz1 - min_z) * inv_cell_z).floor() as isize).clamp(0, hi) as usize;
    (cx0, cx1, cz0, cz1)
}

#[inline]
fn upward_normal(p0: [f32; 3], p1: [f32; 3], p2: [f32; 3]) -> [f32; 3] {
    let e1x = (p1[0] - p0[0]) as f64;
    let e1y = (p1[1] - p0[1]) as f64;
    let e1z = (p1[2] - p0[2]) as f64;
    let e2x = (p2[0] - p0[0]) as f64;
    let e2y = (p2[1] - p0[1]) as f64;
    let e2z = (p2[2] - p0[2]) as f64;
    let mut nx = e1y * e2z - e1z * e2y;
    let mut ny = e1z * e2x - e1x * e2z;
    let mut nz = e1x * e2y - e1y * e2x;
    if ny < 0.0 {
        nx = -nx;
        ny = -ny;
        nz = -nz;
    }
    let len = (nx * nx + ny * ny + nz * nz).sqrt();
    if len > 1e-10 && len.is_finite() {
        [(nx / len) as f32, (ny / len) as f32, (nz / len) as f32]
    } else {
        [0.0, 1.0, 0.0]
    }
}

#[inline]
fn eval_tri_vertical(
    x: f64,
    z: f64,
    p0: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
) -> Option<(f64, [f32; 3])> {
    let (x0, y0, z0) = (p0[0] as f64, p0[1] as f64, p0[2] as f64);
    let (x1, y1, z1) = (p1[0] as f64, p1[1] as f64, p1[2] as f64);
    let (x2, y2, z2) = (p2[0] as f64, p2[1] as f64, p2[2] as f64);
    let denom = (z1 - z2) * (x0 - x2) + (x2 - x1) * (z0 - z2);
    if denom.abs() < 1e-8 {
        return None;
    }
    let inv_d = 1.0 / denom;
    let w0 = ((z1 - z2) * (x - x2) + (x2 - x1) * (z - z2)) * inv_d;
    let w1 = ((z2 - z0) * (x - x2) + (x0 - x2) * (z - z2)) * inv_d;
    let w2 = 1.0 - w0 - w1;
    const EPS: f64 = -1e-5;
    if w0 >= EPS && w1 >= EPS && w2 >= EPS {
        Some((w0 * y0 + w1 * y1 + w2 * y2, upward_normal(p0, p1, p2)))
    } else {
        None
    }
}

#[inline]
fn moller_trumbore_segment(
    orig: [f64; 3],
    dir: [f64; 3],
    p0: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
) -> Option<(f64, [f32; 3])> {
    let v0 = [p0[0] as f64, p0[1] as f64, p0[2] as f64];
    let e1 = [p1[0] as f64 - v0[0], p1[1] as f64 - v0[1], p1[2] as f64 - v0[2]];
    let e2 = [p2[0] as f64 - v0[0], p2[1] as f64 - v0[1], p2[2] as f64 - v0[2]];
    let h = [
        dir[1] * e2[2] - dir[2] * e2[1],
        dir[2] * e2[0] - dir[0] * e2[2],
        dir[0] * e2[1] - dir[1] * e2[0],
    ];
    let a = e1[0] * h[0] + e1[1] * h[1] + e1[2] * h[2];
    if a.abs() < 1e-8 {
        return None;
    }
    let f = 1.0 / a;
    let s = [orig[0] - v0[0], orig[1] - v0[1], orig[2] - v0[2]];
    let u = f * (s[0] * h[0] + s[1] * h[1] + s[2] * h[2]);
    if !(-1e-5..=1.0 + 1e-5).contains(&u) {
        return None;
    }
    let q = [
        s[1] * e1[2] - s[2] * e1[1],
        s[2] * e1[0] - s[0] * e1[2],
        s[0] * e1[1] - s[1] * e1[0],
    ];
    let v = f * (dir[0] * q[0] + dir[1] * q[1] + dir[2] * q[2]);
    if v < -1e-5 || u + v > 1.0 + 1e-5 {
        return None;
    }
    let t = f * (e2[0] * q[0] + e2[1] * q[1] + e2[2] * q[2]);
    if (1e-4..=1.0).contains(&t) {
        Some((t, upward_normal(p0, p1, p2)))
    } else {
        None
    }
}
