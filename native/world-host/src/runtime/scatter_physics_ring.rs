// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Decision #5 3-class scatter physics split, compact tombstone bitset/hash
//! filter, and integer-hash active-ring collider (`3x3` / `5x5` tiles, ~32-64 m)
//! using XXHash32 + PCG32 matching `procedural_scatter.wgsl` bit-for-bit.

use std::collections::BTreeSet;

pub const DECISION5_MIN_COLLIDABLE_SPACING_M: f32 = 1.5;
pub const MAX_SCATTER_LAYERS: usize = 32;
pub const TOMBSTONE_EMPTY: u32 = 0xFFFF_FFFF;
pub const TOMBSTONE_MAX_PROBE: usize = 16;
const SENTINEL_NONE: u32 = u32::MAX;

const XXH_PRIME32_1: u32 = 0x9E37_79B1;
const XXH_PRIME32_2: u32 = 0x85EB_CA77;
const XXH_PRIME32_3: u32 = 0xC2B2_AE3D;
const XXH_PRIME32_4: u32 = 0x27D4_EB2F;
const SCATTER_CANONICAL_SEED: u32 = 0x6A09_E667;
const PCG32_MULT: u32 = 747_796_405;
const PCG32_OUT_MULT: u32 = 277_803_737;
const INV_2_POW_24: f32 = 1.0 / 16_777_216.0;
const TWO_PI: f32 = core::f32::consts::TAU;

/// Decision #5 3-class physics ownership split for procedural scatter layers.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScatterPhysicsClass {
    PersistentLandmarkInst = 0,
    CollidableActiveRing = 1,
    GpuOnlyMicroEcology = 2,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScatterPhysicsError {
    SpacingBelowMinimum { min_spacing_m: f32 },
    InvalidLayerId { layer_id: u8 },
    InvalidTileGeometry,
    InvalidRingRadius,
}

/// Classifies a scatter layer per Decision #5 (`collidable: true` requires `min_spacing_m >= 1.5`).
pub fn classify_scatter_layer(
    is_persistent_landmark: bool,
    collidable: bool,
    min_spacing_m: f32,
) -> Result<ScatterPhysicsClass, ScatterPhysicsError> {
    if is_persistent_landmark { return Ok(ScatterPhysicsClass::PersistentLandmarkInst); }
    if collidable {
        if !min_spacing_m.is_finite() || min_spacing_m < DECISION5_MIN_COLLIDABLE_SPACING_M {
            return Err(ScatterPhysicsError::SpacingBelowMinimum { min_spacing_m });
        }
        return Ok(ScatterPhysicsClass::CollidableActiveRing);
    }
    Ok(ScatterPhysicsClass::GpuOnlyMicroEcology)
}

#[inline]
pub fn enforce_scatter_spacing(collidable: bool, min_spacing_m: f32) -> f32 {
    let base = if min_spacing_m.is_finite() { min_spacing_m.max(0.0) } else { 0.0 };
    if collidable { base.max(DECISION5_MIN_COLLIDABLE_SPACING_M) } else { base }
}

#[inline]
pub const fn pack_pick_id(layer_id: u8, instance_seed_id: u32) -> u32 {
    ((layer_id as u32) << 24) | (instance_seed_id & 0x00FF_FFFF)
}

#[inline]
pub const fn unpack_pick_id(packed: u32) -> (u8, u32) { ((packed >> 24) as u8, packed & 0x00FF_FFFF) }

#[inline]
fn xxh32_round(acc: u32, lane: u32) -> u32 {
    acc.wrapping_add(lane.wrapping_mul(XXH_PRIME32_2)).rotate_left(13).wrapping_mul(XXH_PRIME32_1)
}

/// Bit-exact XXHash32 over 5 quantized canonical words (matches WGSL).
#[inline]
pub fn xxhash32_seed5_with_seed(
    tile_q_x: i32, tile_q_z: i32, cell_id: u32, layer_id: u32, archetype_hash: u32, seed: u32,
) -> u32 {
    let v1 = xxh32_round(seed.wrapping_add(XXH_PRIME32_1).wrapping_add(XXH_PRIME32_2), tile_q_x as u32);
    let v2 = xxh32_round(seed.wrapping_add(XXH_PRIME32_2), tile_q_z as u32);
    let v3 = xxh32_round(seed, cell_id);
    let v4 = xxh32_round(seed.wrapping_sub(XXH_PRIME32_1), layer_id);
    let mut h = v1.rotate_left(1).wrapping_add(v2.rotate_left(7))
        .wrapping_add(v3.rotate_left(12)).wrapping_add(v4.rotate_left(18));
    h = h.wrapping_add(20).wrapping_add(archetype_hash.wrapping_mul(XXH_PRIME32_3));
    h = h.rotate_left(17).wrapping_mul(XXH_PRIME32_4);
    h ^= h >> 15; h = h.wrapping_mul(XXH_PRIME32_2);
    h ^= h >> 13; h = h.wrapping_mul(XXH_PRIME32_3);
    h ^ (h >> 16)
}

#[inline]
pub fn xxhash32_seed5(tile_q_x: i32, tile_q_z: i32, cell_id: u32, layer_id: u32, archetype_hash: u32) -> u32 {
    xxhash32_seed5_with_seed(tile_q_x, tile_q_z, cell_id, layer_id, archetype_hash, SCATTER_CANONICAL_SEED)
}

#[inline]
pub fn pcg32_step(state: &mut u32, inc: u32) -> u32 {
    let old = *state;
    *state = old.wrapping_mul(PCG32_MULT).wrapping_add(inc | 1);
    let word = ((old >> ((old >> 28) + 4)) ^ old).wrapping_mul(PCG32_OUT_MULT);
    (word >> 22) ^ word
}

#[inline]
pub fn pcg32_unit_f32(state: &mut u32, inc: u32) -> f32 { ((pcg32_step(state, inc) >> 8) as f32) * INV_2_POW_24 }

#[inline]
pub fn tombstone_hash(packed_pick: u32) -> u32 {
    xxhash32_seed5_with_seed((packed_pick >> 24) as i32, 0, packed_pick & 0x00FF_FFFF, packed_pick >> 24, XXH_PRIME32_1, SCATTER_CANONICAL_SEED)
}

/// Packed GPU tombstone buffer layout matching `procedural_scatter.wgsl` binding 5.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuTombstoneBuffer {
    pub bitset_words: u32,
    pub table_mask: u32,
    pub entry_count: u32,
    pub words: Vec<u32>,
}

/// Compact deterministic bitset + exact set of felled/excavated scatter instances.
#[derive(Clone, Debug)]
pub struct TombstoneFilter { bitset: Vec<u32>, exact: BTreeSet<u32> }

impl Default for TombstoneFilter { fn default() -> Self { Self::new(256) } }

impl TombstoneFilter {
    pub fn new(bitset_words: usize) -> Self { Self { bitset: vec![0u32; bitset_words.max(1)], exact: BTreeSet::new() } }
    pub fn len(&self) -> usize { self.exact.len() }
    pub fn is_empty(&self) -> bool { self.exact.is_empty() }
    pub fn bitset_words(&self) -> usize { self.bitset.len() }

    pub fn mark_tombstoned(&mut self, layer_id: u8, instance_seed_id: u32) -> bool {
        let packed = pack_pick_id(layer_id, instance_seed_id);
        let inserted = self.exact.insert(packed);
        if inserted {
            let bit = (tombstone_hash(packed) as usize) % (self.bitset.len() * 32);
            self.bitset[bit >> 5] |= 1u32 << (bit & 31);
        }
        inserted
    }

    pub fn remove(&mut self, layer_id: u8, instance_seed_id: u32) -> bool {
        let removed = self.exact.remove(&pack_pick_id(layer_id, instance_seed_id));
        if removed {
            self.bitset.fill(0);
            let nbits = self.bitset.len() * 32;
            for &p in &self.exact {
                let bit = (tombstone_hash(p) as usize) % nbits;
                self.bitset[bit >> 5] |= 1u32 << (bit & 31);
            }
        }
        removed
    }

    #[inline]
    pub fn is_packed_tombstoned(&self, packed: u32) -> bool {
        if self.exact.is_empty() { return false; }
        let bit = (tombstone_hash(packed) as usize) % (self.bitset.len() * 32);
        (self.bitset[bit >> 5] & (1u32 << (bit & 31))) != 0 && self.exact.contains(&packed)
    }

    #[inline]
    pub fn is_tombstoned(&self, layer_id: u8, instance_seed_id: u32) -> bool {
        self.is_packed_tombstoned(pack_pick_id(layer_id, instance_seed_id))
    }

    /// Exports exact `[bitset..., open_addressed_slots...]` layout for WGSL binding 5.
    pub fn export_gpu_tombstone_buffer(&self) -> GpuTombstoneBuffer {
        let bitset_words = self.bitset.len();
        let mut table_cap = self.exact.len().saturating_mul(2).max(16).next_power_of_two();
        let mut table = vec![TOMBSTONE_EMPTY; table_cap];
        loop {
            table.fill(TOMBSTONE_EMPTY);
            let mask = table_cap - 1;
            let mut overflow = false;
            for &packed in &self.exact {
                let h = tombstone_hash(packed) as usize;
                let mut placed = false;
                for probe in 0..TOMBSTONE_MAX_PROBE {
                    let slot = (h + probe) & mask;
                    if table[slot] == TOMBSTONE_EMPTY { table[slot] = packed; placed = true; break; }
                }
                if !placed { overflow = true; break; }
            }
            if !overflow || table_cap >= (1 << 20) { break; }
            table_cap <<= 1;
            table.resize(table_cap, TOMBSTONE_EMPTY);
        }
        let mut words = Vec::with_capacity(bitset_words + table_cap);
        words.extend_from_slice(&self.bitset);
        words.extend_from_slice(&table);
        GpuTombstoneBuffer { bitset_words: bitset_words as u32, table_mask: (table_cap - 1) as u32, entry_count: self.exact.len() as u32, words }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveRingSpan { Ring3x3 = 1, Ring5x5 = 2 }

impl ActiveRingSpan {
    #[inline] pub const fn half_extent_tiles(self) -> i32 { self as i32 }
    #[inline] pub const fn tile_count(self) -> usize { let s = (self as usize) * 2 + 1; s * s }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScatterRingLayerSpec {
    pub layer_id: u8, pub archetype_hash: u32,
    pub tile_size_m: f32, pub cell_size_m: f32, pub cells_per_axis: u32,
    pub min_spacing_m: f32, pub collider_radius_m: f32, pub collider_height_m: f32,
    pub spawn_probability: f32, pub scale_range: [f32; 2], pub age_range: [f32; 2],
    pub is_persistent_landmark: bool, pub collidable: bool,
}

/// Compact cylinder/sphere collider entry in the `quad_bvh64`-compatible ring table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingColliderEntry {
    pub canonical_x: f64, pub canonical_z: f64, pub rel_pos: [f32; 3],
    pub radius_m: f32, pub height_m: f32, pub yaw_rad: f32,
    pub packed_pick_id: u32, pub layer_id: u8, pub instance_seed_id: u32,
}

/// Fixed-slice integer-hash spatial cell table around the active actor/vehicle.
pub struct ActiveRingCollider {
    span: ActiveRingSpan, radius_m: f32, grid_cell_m: f32, max_collider_radius_m: f32,
    hash_mask: u32, center_tile: (i32, i32), origin_rebase_xz: [f64; 2],
    colliders: Vec<RingColliderEntry>, bucket_heads: Vec<u32>, next_links: Vec<u32>,
}

impl ActiveRingCollider {
    pub fn new(span: ActiveRingSpan, radius_m: f32, grid_cell_m: f32, bucket_pow2: u32) -> Result<Self, ScatterPhysicsError> {
        if !radius_m.is_finite() || radius_m <= 0.0 || !grid_cell_m.is_finite() || grid_cell_m <= 0.0 {
            return Err(ScatterPhysicsError::InvalidRingRadius);
        }
        let buckets = 1usize << bucket_pow2.clamp(4, 14);
        Ok(Self {
            span, radius_m, grid_cell_m, max_collider_radius_m: 0.0,
            hash_mask: (buckets - 1) as u32, center_tile: (0, 0), origin_rebase_xz: [0.0, 0.0],
            colliders: Vec::new(), bucket_heads: vec![SENTINEL_NONE; buckets], next_links: Vec::new(),
        })
    }

    pub fn colliders(&self) -> &[RingColliderEntry] { &self.colliders }
    pub fn center_tile(&self) -> (i32, i32) { self.center_tile }
    pub fn span(&self) -> ActiveRingSpan { self.span }
    pub fn radius_m(&self) -> f32 { self.radius_m }

    #[inline]
    fn cell_hash(&self, cx: i32, cz: i32) -> usize { (xxhash32_seed5(cx, cz, 0, 0, XXH_PRIME32_1) & self.hash_mask) as usize }

    /// Rebuilds active-ring colliders in canonical `f64` coordinates before `f64 -> f32` rebase.
    pub fn rebuild<F>(
        &mut self, actor_canonical_xyz: [f64; 3], origin_rebase_xyz: [f64; 3], tile_size_m: f32,
        layers: &[ScatterRingLayerSpec], tombstones: &TombstoneFilter, mut sample_ground_y: F,
    ) -> Result<usize, ScatterPhysicsError>
    where F: FnMut(f64, f64) -> Option<f32> {
        if !tile_size_m.is_finite() || tile_size_m <= 0.0 { return Err(ScatterPhysicsError::InvalidTileGeometry); }
        let ts = f64::from(tile_size_m);
        let (center_tx, center_tz) = ((actor_canonical_xyz[0] / ts).floor() as i32, (actor_canonical_xyz[2] / ts).floor() as i32);
        self.center_tile = (center_tx, center_tz);
        self.origin_rebase_xz = [origin_rebase_xyz[0], origin_rebase_xyz[2]];
        self.max_collider_radius_m = 0.0;
        self.colliders.clear(); self.next_links.clear(); self.bucket_heads.fill(SENTINEL_NONE);
        let r2 = f64::from(self.radius_m) * f64::from(self.radius_m);
        let half = self.span.half_extent_tiles();
        for layer in layers {
            if usize::from(layer.layer_id) >= MAX_SCATTER_LAYERS { return Err(ScatterPhysicsError::InvalidLayerId { layer_id: layer.layer_id }); }
            if !layer.cell_size_m.is_finite() || layer.cell_size_m <= 0.0 || layer.cells_per_axis == 0 {
                return Err(ScatterPhysicsError::InvalidTileGeometry);
            }
            if classify_scatter_layer(layer.is_persistent_landmark, layer.collidable, layer.min_spacing_m)? != ScatterPhysicsClass::CollidableActiveRing { continue; }
            let inc = (u32::from(layer.layer_id) << 1) | 1;
            let margin = (0.5 * layer.min_spacing_m).min(0.49 * layer.cell_size_m);
            let span_j = (layer.cell_size_m - 2.0 * margin).max(0.0);
            let total_cells = layer.cells_per_axis.saturating_mul(layer.cells_per_axis);
            for dz in -half..=half {
                for dx in -half..=half {
                    let (tx, tz) = (center_tx + dx, center_tz + dz);
                    let (tile_ox, tile_oz) = (f64::from(tx) * ts, f64::from(tz) * ts);
                    for cell_id in 0..total_cells {
                        let seed = xxhash32_seed5(tx, tz, cell_id, u32::from(layer.layer_id), layer.archetype_hash);
                        let seed_24 = seed & 0x00FF_FFFF;
                        if tombstones.is_tombstoned(layer.layer_id, seed_24) { continue; }
                        let mut rng = seed;
                        if pcg32_unit_f32(&mut rng, inc) > layer.spawn_probability { continue; }
                        let (cx_i, cz_i) = (cell_id % layer.cells_per_axis, cell_id / layer.cells_per_axis);
                        let canon_x = tile_ox + f64::from((cx_i as f32) * layer.cell_size_m + margin + pcg32_unit_f32(&mut rng, inc) * span_j);
                        let canon_z = tile_oz + f64::from((cz_i as f32) * layer.cell_size_m + margin + pcg32_unit_f32(&mut rng, inc) * span_j);
                        let (adx, adz) = (canon_x - actor_canonical_xyz[0], canon_z - actor_canonical_xyz[2]);
                        if adx * adx + adz * adz > r2 { continue; }
                        let Some(ground_y) = sample_ground_y(canon_x, canon_z) else { continue };
                        let yaw_rad = pcg32_unit_f32(&mut rng, inc) * TWO_PI;
                        let age = layer.age_range[0] + (layer.age_range[1] - layer.age_range[0]) * pcg32_unit_f32(&mut rng, inc);
                        let scale = (layer.scale_range[0] + (layer.scale_range[1] - layer.scale_range[0]) * pcg32_unit_f32(&mut rng, inc))
                            * (0.65 + 0.35 * age.clamp(0.0, 1.0));
                        let rel_pos = [(canon_x - origin_rebase_xyz[0]) as f32, (f64::from(ground_y) - origin_rebase_xyz[1]) as f32, (canon_z - origin_rebase_xyz[2]) as f32];
                        let rad = layer.collider_radius_m * scale;
                        if rad > self.max_collider_radius_m { self.max_collider_radius_m = rad; }
                        let idx = self.colliders.len() as u32;
                        let bucket = self.cell_hash((canon_x / f64::from(self.grid_cell_m)).floor() as i32, (canon_z / f64::from(self.grid_cell_m)).floor() as i32);
                        self.next_links.push(self.bucket_heads[bucket]);
                        self.bucket_heads[bucket] = idx;
                        self.colliders.push(RingColliderEntry {
                            canonical_x: canon_x, canonical_z: canon_z, rel_pos,
                            radius_m: rad, height_m: layer.collider_height_m * scale, yaw_rad,
                            packed_pick_id: pack_pick_id(layer.layer_id, seed_24), layer_id: layer.layer_id, instance_seed_id: seed_24,
                        });
                    }
                }
            }
        }
        Ok(self.colliders.len())
    }

    /// O(1)-expected spatial-hash radius query in origin-relative XZ coordinates.
    pub fn query_radius_into(&self, rel_x: f32, rel_z: f32, query_radius_m: f32, out: &mut Vec<RingColliderEntry>) {
        out.clear();
        if self.colliders.is_empty() || query_radius_m < 0.0 { return; }
        let (cx0, cz0) = (self.origin_rebase_xz[0] + f64::from(rel_x), self.origin_rebase_xz[1] + f64::from(rel_z));
        let (gc, pad) = (f64::from(self.grid_cell_m), f64::from(query_radius_m + self.max_collider_radius_m));
        for cz in (((cz0 - pad) / gc).floor() as i32)..=(((cz0 + pad) / gc).floor() as i32) {
            for cx in (((cx0 - pad) / gc).floor() as i32)..=(((cx0 + pad) / gc).floor() as i32) {
                let mut idx = self.bucket_heads[self.cell_hash(cx, cz)];
                while idx != SENTINEL_NONE {
                    let e = self.colliders[idx as usize];
                    let (dx, dz, r_sum) = (e.rel_pos[0] - rel_x, e.rel_pos[2] - rel_z, query_radius_m + e.radius_m);
                    if dx * dx + dz * dz <= r_sum * r_sum { out.push(e); }
                    idx = self.next_links[idx as usize];
                }
            }
        }
    }

    /// Zero-allocation cylinder overlap check for fixed-timestep actor collision.
    pub fn query_cylinder_hit(&self, rel_x: f32, rel_y: f32, rel_z: f32, actor_r: f32, actor_h: f32) -> Option<&RingColliderEntry> {
        let (cx0, cz0) = (self.origin_rebase_xz[0] + f64::from(rel_x), self.origin_rebase_xz[1] + f64::from(rel_z));
        let (gc, pad) = (f64::from(self.grid_cell_m), f64::from(actor_r + self.max_collider_radius_m));
        for cz in (((cz0 - pad) / gc).floor() as i32)..=(((cz0 + pad) / gc).floor() as i32) {
            for cx in (((cx0 - pad) / gc).floor() as i32)..=(((cx0 + pad) / gc).floor() as i32) {
                let mut idx = self.bucket_heads[self.cell_hash(cx, cz)];
                while idx != SENTINEL_NONE {
                    let e = &self.colliders[idx as usize];
                    let (dx, dz, r_sum) = (e.rel_pos[0] - rel_x, e.rel_pos[2] - rel_z, actor_r + e.radius_m);
                    if rel_y <= e.rel_pos[1] + e.height_m && rel_y + actor_h >= e.rel_pos[1] && dx * dx + dz * dz <= r_sum * r_sum {
                        return Some(e);
                    }
                    idx = self.next_links[idx as usize];
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree_layer(spacing: f32) -> ScatterRingLayerSpec {
        ScatterRingLayerSpec {
            layer_id: 2, archetype_hash: 0xABCD_1234, tile_size_m: 16.0, cell_size_m: 4.0,
            cells_per_axis: 4, min_spacing_m: spacing, collider_radius_m: 0.4, collider_height_m: 6.0,
            spawn_probability: 1.0, scale_range: [0.9, 1.2], age_range: [0.5, 1.0],
            is_persistent_landmark: false, collidable: true,
        }
    }

    #[test]
    fn decision5_three_class_split_and_spacing_enforcement() {
        assert_eq!(classify_scatter_layer(true, true, 0.1), Ok(ScatterPhysicsClass::PersistentLandmarkInst));
        assert_eq!(classify_scatter_layer(false, true, 1.5), Ok(ScatterPhysicsClass::CollidableActiveRing));
        assert_eq!(classify_scatter_layer(false, false, 0.1), Ok(ScatterPhysicsClass::GpuOnlyMicroEcology));
        assert!(matches!(classify_scatter_layer(false, true, 1.49), Err(ScatterPhysicsError::SpacingBelowMinimum { .. })));
        assert!(matches!(classify_scatter_layer(false, true, f32::NAN), Err(ScatterPhysicsError::SpacingBelowMinimum { .. })));
        assert_eq!(enforce_scatter_spacing(true, 0.3), DECISION5_MIN_COLLIDABLE_SPACING_M);
    }

    #[test]
    fn rebase_invariance_512_and_1024_shifts() {
        let (layers, tomb) = ([tree_layer(1.5)], TombstoneFilter::new(64));
        let mut r0 = ActiveRingCollider::new(ActiveRingSpan::Ring5x5, 48.0, 4.0, 7).unwrap();
        let mut r512 = ActiveRingCollider::new(ActiveRingSpan::Ring5x5, 48.0, 4.0, 7).unwrap();
        let mut r1024 = ActiveRingCollider::new(ActiveRingSpan::Ring5x5, 48.0, 4.0, 7).unwrap();
        r0.rebuild([8.0, 0.0, 8.0], [0.0, 0.0, 0.0], 16.0, &layers, &tomb, |_, _| Some(0.0)).unwrap();
        r512.rebuild([8.0, 0.0, 8.0], [512.0, 0.0, 512.0], 16.0, &layers, &tomb, |_, _| Some(0.0)).unwrap();
        r1024.rebuild([8.0, 0.0, 8.0], [1024.0, 0.0, 1024.0], 16.0, &layers, &tomb, |_, _| Some(0.0)).unwrap();
        assert!(!r0.colliders().is_empty() && r0.colliders().len() == r512.colliders().len() && r0.colliders().len() == r1024.colliders().len());
        for ((a, b), c) in r0.colliders().iter().zip(r512.colliders()).zip(r1024.colliders()) {
            assert_eq!((a.packed_pick_id, a.packed_pick_id), (b.packed_pick_id, c.packed_pick_id));
            assert!(
                (b.rel_pos[0] - (a.rel_pos[0] - 512.0)).abs() <= 1.5e-4
                    && (c.rel_pos[2] - (a.rel_pos[2] - 1024.0)).abs() <= 1.5e-4,
                "rebase drift: a={:?} b={:?} c={:?}",
                a.rel_pos, b.rel_pos, c.rel_pos
            );
        }
    }

    #[test]
    fn tombstone_removal_and_gpu_export_parity() {
        let layers = [tree_layer(1.5)];
        let mut tomb = TombstoneFilter::new(64);
        let mut ring = ActiveRingCollider::new(ActiveRingSpan::Ring3x3, 32.0, 4.0, 7).unwrap();
        let before = ring.rebuild([8.0, 0.0, 8.0], [0.0, 0.0, 0.0], 16.0, &layers, &tomb, |_, _| Some(0.0)).unwrap();
        let felled = ring.colliders()[0];
        assert!(tomb.mark_tombstoned(felled.layer_id, felled.instance_seed_id));
        let gpu = tomb.export_gpu_tombstone_buffer();
        assert_eq!(gpu.entry_count, 1);
        assert!(gpu.words[gpu.bitset_words as usize..].contains(&felled.packed_pick_id));
        let after = ring.rebuild([8.0, 0.0, 8.0], [0.0, 0.0, 0.0], 16.0, &layers, &tomb, |_, _| Some(0.0)).unwrap();
        assert_eq!(after + 1, before);
        assert!(ring.colliders().iter().all(|c| c.packed_pick_id != felled.packed_pick_id));
    }

    #[test]
    fn ring5x5_bounds_and_gpu_only_exclusion() {
        assert_eq!((ActiveRingSpan::Ring3x3.tile_count(), ActiveRingSpan::Ring5x5.tile_count()), (9, 25));
        let mut grass = tree_layer(0.2); grass.collidable = false;
        let tomb = TombstoneFilter::new(64);
        let mut ring = ActiveRingCollider::new(ActiveRingSpan::Ring5x5, 40.0, 4.0, 7).unwrap();
        assert_eq!(ring.rebuild([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], 16.0, &[grass], &tomb, |_, _| Some(0.0)).unwrap(), 0);
        ring.rebuild([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], 16.0, &[tree_layer(1.5)], &tomb, |_, _| Some(0.0)).unwrap();
        assert!(ring.colliders().iter().all(|c| c.canonical_x.hypot(c.canonical_z) <= 40.0001));
        let mut hits = Vec::new();
        ring.query_radius_into(0.0, 0.0, 12.0, &mut hits);
        assert!(hits.iter().all(|h| h.rel_pos[0].hypot(h.rel_pos[2]) <= 12.0 + h.radius_m + 1e-4));
    }
}
