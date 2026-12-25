//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 2D integer tile coordinate decoded from a Morton Z-order index.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MortonTileCoord {
    pub x: u16,
    pub y: u16,
}

/// Bit-interleaving 2D Morton Z-order encoder (`16-bit x, 16-bit y -> u32`).
///
/// Even bits (`0, 2, 4, ...`) encode `x`; odd bits (`1, 3, 5, ...`) encode `y`.
#[must_use]
pub const fn morton_encode_2d(x: u16, y: u16) -> u32 {
    let mut mx = x as u32;
    let mut my = y as u32;
    mx = (mx | (mx << 8)) & 0x00FF_00FF;
    mx = (mx | (mx << 4)) & 0x0F0F_0F0F;
    mx = (mx | (mx << 2)) & 0x3333_3333;
    mx = (mx | (mx << 1)) & 0x5555_5555;
    my = (my | (my << 8)) & 0x00FF_00FF;
    my = (my | (my << 4)) & 0x0F0F_0F0F;
    my = (my | (my << 2)) & 0x3333_3333;
    my = (my | (my << 1)) & 0x5555_5555;
    mx | (my << 1)
}

/// Inverse 2D Morton Z-order decoder (`u32 -> MortonTileCoord { x, y }`).
#[must_use]
pub const fn morton_decode_2d(code: u32) -> MortonTileCoord {
    let mut x = code & 0x5555_5555;
    let mut y = (code >> 1) & 0x5555_5555;
    x = (x | (x >> 1)) & 0x3333_3333;
    x = (x | (x >> 2)) & 0x0F0F_0F0F;
    x = (x | (x >> 4)) & 0x00FF_00FF;
    x = (x | (x >> 8)) & 0x0000_FFFF;
    y = (y | (y >> 1)) & 0x3333_3333;
    y = (y | (y >> 2)) & 0x0F0F_0F0F;
    y = (y | (y >> 4)) & 0x00FF_00FF;
    y = (y | (y >> 8)) & 0x0000_FFFF;
    MortonTileCoord {
        x: x as u16,
        y: y as u16,
    }
}

/// Raw and half-texel-gutter-inset UV bounds for a single tile in [`MortonAtlas2D`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MortonTileUvBounds {
    pub tile_index: u32,
    pub coord: MortonTileCoord,
    pub raw_u0: f32,
    pub raw_v0: f32,
    pub raw_u1: f32,
    pub raw_v1: f32,
    pub u_min: f32,
    pub v_min: f32,
    pub u_max: f32,
    pub v_max: f32,
}

/// `OUT-06` 2D Morton Z-order atlas packer and half-texel gutter UV resolver for
/// `H0WebGl2Safe` 14-texture-unit emulation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MortonAtlas2D {
    pub atlas_width_px: u32,
    pub atlas_height_px: u32,
    pub tiles_per_side_log2: u32,
    pub gutter_texels: f32,
    occupied: Vec<bool>,
    key_to_tile: BTreeMap<String, u32>,
}

impl Default for MortonAtlas2D {
    fn default() -> Self {
        // Default 2048x2048 atlas with 4x4 (16) Morton tiles (512x512 px per tile).
        Self::new(2048, 2048, 2)
    }
}

impl MortonAtlas2D {
    /// Construct a `2^tiles_per_side_log2 x 2^tiles_per_side_log2` Morton Z-order atlas
    /// with default `0.5`-texel half-texel gutter clamping.
    #[must_use]
    pub fn new(atlas_width_px: u32, atlas_height_px: u32, tiles_per_side_log2: u32) -> Self {
        let log2 = tiles_per_side_log2.min(8);
        let side = 1u32 << log2;
        let min_atlas_px = side * 4;
        let width = atlas_width_px.max(min_atlas_px);
        let height = atlas_height_px.max(min_atlas_px);
        let cap = (side * side) as usize;
        Self {
            atlas_width_px: width,
            atlas_height_px: height,
            tiles_per_side_log2: log2,
            gutter_texels: 0.5,
            occupied: vec![false; cap],
            key_to_tile: BTreeMap::new(),
        }
    }

    /// Override the texel gutter inset (clamped to `[0.5, tile_px * 0.25]`).
    #[must_use]
    pub fn with_gutter_texels(mut self, gutter_texels: f32) -> Self {
        if gutter_texels.is_finite() {
            let side = self.tiles_per_side() as f32;
            let max_gutter = ((self.atlas_width_px.min(self.atlas_height_px) as f32) / side) * 0.25;
            self.gutter_texels = gutter_texels.clamp(0.5, max_gutter.max(0.5));
        }
        self
    }

    /// Number of tiles along each axis (`2^tiles_per_side_log2`).
    #[must_use]
    pub const fn tiles_per_side(&self) -> u32 {
        1u32 << self.tiles_per_side_log2
    }

    /// Total tile capacity (`tiles_per_side^2`).
    #[must_use]
    pub const fn tile_capacity(&self) -> u32 {
        let side = self.tiles_per_side();
        side * side
    }

    /// Width and height of one tile in atlas texels.
    #[must_use]
    pub const fn tile_pixel_size(&self) -> [u32; 2] {
        let side = self.tiles_per_side();
        [self.atlas_width_px / side, self.atlas_height_px / side]
    }

    /// Decode `tile_index` if it lies within `[0, tile_capacity())`.
    #[must_use]
    pub const fn tile_coord(&self, tile_index: u32) -> Option<MortonTileCoord> {
        let side = self.tiles_per_side();
        let coord = morton_decode_2d(tile_index);
        if (coord.x as u32) < side && (coord.y as u32) < side {
            Some(coord)
        } else {
            None
        }
    }

    /// Return the raw and half-texel-gutter-clamped UV bounds for `tile_index`.
    #[must_use]
    pub fn tile_uv_bounds(&self, tile_index: u32) -> Option<MortonTileUvBounds> {
        let coord = self.tile_coord(tile_index)?;
        let side = self.tiles_per_side() as f32;
        let tile_span = 1.0 / side;
        let raw_u0 = f32::from(coord.x) * tile_span;
        let raw_v0 = f32::from(coord.y) * tile_span;
        let raw_u1 = raw_u0 + tile_span;
        let raw_v1 = raw_v0 + tile_span;

        let half_texel_u =
            (self.gutter_texels.max(0.5) / (self.atlas_width_px as f32)).min(tile_span * 0.25);
        let half_texel_v =
            (self.gutter_texels.max(0.5) / (self.atlas_height_px as f32)).min(tile_span * 0.25);

        Some(MortonTileUvBounds {
            tile_index,
            coord,
            raw_u0,
            raw_v0,
            raw_u1,
            raw_v1,
            u_min: raw_u0 + half_texel_u,
            v_min: raw_v0 + half_texel_v,
            u_max: raw_u1 - half_texel_u,
            v_max: raw_v1 - half_texel_v,
        })
    }

    /// Checked UV lookup with half-texel gutter clamping; returns `None` if `tile_index` is out of bounds.
    #[must_use]
    pub fn try_atlas_uv_for_tile(
        &self,
        tile_index: u32,
        local_uv: [f32; 2],
    ) -> Option<[f32; 2]> {
        let bounds = self.tile_uv_bounds(tile_index)?;
        let lu = if local_uv[0].is_finite() {
            local_uv[0].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let lv = if local_uv[1].is_finite() {
            local_uv[1].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let u = bounds.u_min + lu * (bounds.u_max - bounds.u_min);
        let v = bounds.v_min + lv * (bounds.v_max - bounds.v_min);
        Some([u, v])
    }

    /// Map `local_uv` (`[0, 1]^2`) into `tile_index` inside the Morton Z-order atlas with
    /// half-texel gutter clamping to prevent bilinear bleed across adjacent tiles.
    #[must_use]
    pub fn atlas_uv_for_tile(&self, tile_index: u32, local_uv: [f32; 2]) -> [f32; 2] {
        let cap = self.tile_capacity().max(1);
        let safe_index = tile_index % cap;
        self.try_atlas_uv_for_tile(safe_index, local_uv)
            .unwrap_or([0.5, 0.5])
    }

    /// Map `local_uv` into one of the four `OUT-06` 2x2 sub-quadrants (`0..4`: `(0,0)`, `(1,0)`,
    /// `(0,1)`, `(1,1)`) inside `tile_index`, applying half-texel gutter clamping per sub-quadrant.
    #[must_use]
    pub fn atlas_uv_for_subquadrant(
        &self,
        tile_index: u32,
        subquadrant: u8,
        local_uv: [f32; 2],
    ) -> [f32; 2] {
        let cap = self.tile_capacity().max(1);
        let safe_index = tile_index % cap;
        let Some(bounds) = self.tile_uv_bounds(safe_index) else {
            return [0.5, 0.5];
        };
        let sub_span_u = (bounds.raw_u1 - bounds.raw_u0) * 0.5;
        let sub_span_v = (bounds.raw_v1 - bounds.raw_v0) * 0.5;
        let q = subquadrant & 3;
        let qx = f32::from(q & 1);
        let qy = f32::from((q >> 1) & 1);
        let q_u0 = bounds.raw_u0 + qx * sub_span_u;
        let q_v0 = bounds.raw_v0 + qy * sub_span_v;
        let q_u1 = q_u0 + sub_span_u;
        let q_v1 = q_v0 + sub_span_v;

        let half_u =
            (self.gutter_texels.max(0.5) / (self.atlas_width_px as f32)).min(sub_span_u * 0.25);
        let half_v =
            (self.gutter_texels.max(0.5) / (self.atlas_height_px as f32)).min(sub_span_v * 0.25);
        let u_min = q_u0 + half_u;
        let u_max = q_u1 - half_u;
        let v_min = q_v0 + half_v;
        let v_max = q_v1 - half_v;

        let lu = if local_uv[0].is_finite() {
            local_uv[0].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let lv = if local_uv[1].is_finite() {
            local_uv[1].clamp(0.0, 1.0)
        } else {
            0.0
        };
        [u_min + lu * (u_max - u_min), v_min + lv * (v_max - v_min)]
    }

    /// Allocate (or return existing) Morton Z-order tile slot for `asset_key`.
    pub fn allocate_tile(&mut self, asset_key: &str) -> Option<u32> {
        if let Some(&existing) = self.key_to_tile.get(asset_key) {
            return Some(existing);
        }
        let slot = self.occupied.iter().position(|&used| !used)?;
        self.occupied[slot] = true;
        let idx = slot as u32;
        self.key_to_tile.insert(asset_key.to_string(), idx);
        Some(idx)
    }

    /// Lookup already-allocated tile index for `asset_key`.
    #[must_use]
    pub fn tile_for_key(&self, asset_key: &str) -> Option<u32> {
        self.key_to_tile.get(asset_key).copied()
    }

    /// Release an allocated tile slot for `asset_key`.
    pub fn release_tile(&mut self, asset_key: &str) -> bool {
        let Some(idx) = self.key_to_tile.remove(asset_key) else {
            return false;
        };
        if let Some(slot) = self.occupied.get_mut(idx as usize) {
            *slot = false;
        }
        true
    }

    /// Count of currently allocated Morton atlas tiles.
    #[must_use]
    pub fn allocated_tile_count(&self) -> usize {
        self.key_to_tile.len()
    }
}
