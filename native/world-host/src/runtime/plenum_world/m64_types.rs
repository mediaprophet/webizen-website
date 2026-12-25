//! `.m64` (`m64\0` v1/v2/v3) constants, hydrology/strata grid types, CRC-32C, and LE helpers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};

pub const M64_CONTAINER_MAGIC: [u8; 4] = *b"m64\0";
pub const E64_CONTAINER_MAGIC: [u8; 4] = *b"e64\0";
pub const M64_LRM3_MAGIC: [u8; 4] = *b"LRM3";
pub const M64_GRM3_MAGIC: [u8; 4] = *b"GRM3";
pub const M64_MODE_STRATA_COLUMN: u8 = 0x02;
pub const M64_MODE_PHASE_JUNCTURE_CSG: u8 = 0x03;
pub const M64_FLAG_LOCAL_METRIC_LRM3_BIT: u32 = 1 << 5;
pub const M64_CODEC_RAW: u8 = 0;
pub const M64_CODEC_LEGACY_PREFIX: u8 = 2;
pub const M64_CODEC_BLAKE3_TRAILER: u8 = 3;
pub const M64_BLAKE3_TRAILER_BYTES: usize = 64;
pub const M64_MAX_DECODE_BYTES: usize = 64 * 1024 * 1024;
pub const M64_MAX_CHUNKS: usize = 16_384;
pub const M64_MAX_RECORDS: usize = 4_194_304;
pub const DEFAULT_NATURAL_REGOLITH_SHEAR_KPA: f32 = 45.0;

/// Per-cell decoded hydrological & soil-mechanical properties from `M64StrataColumnRecord`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct M64CellHydrology {
    /// Flowing surface water depth (`m`), derived from `surface_fluid_depth_mm`.
    pub fluid_depth_m: f32,
    /// Horizontal 2D channel flow velocity (`[vx_mps, vz_mps]`), derived from `fluid_velocity_xy` (`mm/s`).
    pub flow_xy_mps: [f32; 2],
    /// Homogenized Mohr-Coulomb bulk shear strength (`kPa`).
    pub bulk_shear_strength_kpa: f32,
    /// Depth from surface to phreatic water table (`m`).
    pub water_table_depth_m: f32,
    /// Upper horizon ConstituentLUT index (`layer_lut_index[0]`).
    pub top_layer_lut_index: u8,
    /// Upper horizon volumetric moisture (`0..=255`).
    pub top_layer_moisture_u8: u8,
}

/// Decoded `m64\0` (`v1`, `v2`, or `v3`) `Mode 0x02` heightfield, hydrology & soil-shear grid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecodedM64StrataGrid {
    pub version: u32,
    pub header_bytes: usize,
    pub grid_size: [usize; 2],
    pub cell_spacing_m: f64,
    pub spatial_origin_lat_lon: [f64; 2],
    pub elevation_datum_m: f64,
    pub vertical_scale: f64,
    pub scene_local_y_offset_m: f64,
    pub legacy_subterranean_datum_rebased: bool,
    pub applied_datum_rebase_m: f64,
    /// Row-major (`iz * nx + ix`) calibrated surface elevations in metres.
    pub heights_m: Vec<f32>,
    /// Row-major (`iz * nx + ix`) hydrological & Mohr-Coulomb soil-shear samples.
    pub cells: Vec<M64CellHydrology>,
}

impl DecodedM64StrataGrid {
    /// Bilinearly sample `(elevation_m, fluid_depth_m, flow_xy_mps, shear_kpa)` at world `(x, z)`
    /// mapped across `[min_xz, max_xz]`.
    pub fn sample_bilinear_xz(
        &self,
        min_xz: [f64; 2],
        max_xz: [f64; 2],
        x: f64,
        z: f64,
    ) -> (f64, f64, [f32; 2], f32) {
        let [nx, nz] = self.grid_size;
        if nx == 0 || nz == 0 || self.heights_m.is_empty() {
            return (0.0, 0.0, [0.0, 0.0], DEFAULT_NATURAL_REGOLITH_SHEAR_KPA);
        }
        if nx == 1 && nz == 1 {
            let c = self.cells.first().copied().unwrap_or_default();
            return (
                self.heights_m[0] as f64,
                c.fluid_depth_m as f64,
                c.flow_xy_mps,
                c.bulk_shear_strength_kpa,
            );
        }

        let span_x = (max_xz[0] - min_xz[0]).max(1.0e-6);
        let span_z = (max_xz[1] - min_xz[1]).max(1.0e-6);
        let fx = (((x - min_xz[0]) / span_x) * ((nx.saturating_sub(1)) as f64))
            .clamp(0.0, (nx.saturating_sub(1)) as f64);
        let fz = (((z - min_xz[1]) / span_z) * ((nz.saturating_sub(1)) as f64))
            .clamp(0.0, (nz.saturating_sub(1)) as f64);

        let ix0 = (fx.floor() as usize).min(nx.saturating_sub(1));
        let iz0 = (fz.floor() as usize).min(nz.saturating_sub(1));
        let ix1 = (ix0 + 1).min(nx.saturating_sub(1));
        let iz1 = (iz0 + 1).min(nz.saturating_sub(1));
        let tx = (fx - ix0 as f64).clamp(0.0, 1.0);
        let tz = (fz - iz0 as f64).clamp(0.0, 1.0);
        let txf = tx as f32;
        let tzf = tz as f32;

        let i00 = iz0 * nx + ix0;
        let i10 = iz0 * nx + ix1;
        let i01 = iz1 * nx + ix0;
        let i11 = iz1 * nx + ix1;

        let h0 = (self.heights_m[i00] as f64) * (1.0 - tx) + (self.heights_m[i10] as f64) * tx;
        let h1 = (self.heights_m[i01] as f64) * (1.0 - tx) + (self.heights_m[i11] as f64) * tx;
        let elev_m = h0 * (1.0 - tz) + h1 * tz;

        let c00 = self.cells[i00];
        let c10 = self.cells[i10];
        let c01 = self.cells[i01];
        let c11 = self.cells[i11];

        let d0 = (c00.fluid_depth_m as f64) * (1.0 - tx) + (c10.fluid_depth_m as f64) * tx;
        let d1 = (c01.fluid_depth_m as f64) * (1.0 - tx) + (c11.fluid_depth_m as f64) * tx;
        let fluid_depth_m = (d0 * (1.0 - tz) + d1 * tz).max(0.0);

        let vx0 = c00.flow_xy_mps[0] * (1.0 - txf) + c10.flow_xy_mps[0] * txf;
        let vx1 = c01.flow_xy_mps[0] * (1.0 - txf) + c11.flow_xy_mps[0] * txf;
        let vz0 = c00.flow_xy_mps[1] * (1.0 - txf) + c10.flow_xy_mps[1] * txf;
        let vz1 = c01.flow_xy_mps[1] * (1.0 - txf) + c11.flow_xy_mps[1] * txf;
        let flow_xy_mps = [vx0 * (1.0 - tzf) + vx1 * tzf, vz0 * (1.0 - tzf) + vz1 * tzf];

        let s0 = c00.bulk_shear_strength_kpa * (1.0 - txf) + c10.bulk_shear_strength_kpa * txf;
        let s1 = c01.bulk_shear_strength_kpa * (1.0 - txf) + c11.bulk_shear_strength_kpa * txf;
        let shear_kpa = (s0 * (1.0 - tzf) + s1 * tzf).max(1.0);

        (elev_m, fluid_depth_m, flow_xy_mps, shear_kpa)
    }
}

#[inline]
pub(super) fn m64_crc32c_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0x82F6_3B78 & mask);
        }
    }
    crc
}

#[inline]
pub fn m64_crc32c(bytes: &[u8]) -> u32 {
    !m64_crc32c_update(0xFFFF_FFFF, bytes)
}

#[inline]
pub(super) fn m64_header_crc_covering_flags(hdr64: &[u8]) -> u32 {
    let crc = m64_crc32c_update(0xFFFF_FFFF, &hdr64[..0x38]);
    !m64_crc32c_update(crc, &hdr64[0x3C..0x40])
}

#[inline]
pub(super) fn le_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

#[inline]
pub(super) fn le_i16(b: &[u8], off: usize) -> i16 {
    i16::from_le_bytes([b[off], b[off + 1]])
}

#[inline]
pub(super) fn le_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
pub(super) fn le_i32(b: &[u8], off: usize) -> i32 {
    i32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
pub(super) fn le_u64(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        b[off],
        b[off + 1],
        b[off + 2],
        b[off + 3],
        b[off + 4],
        b[off + 5],
        b[off + 6],
        b[off + 7],
    ])
}

#[inline]
pub(super) fn le_f32(b: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
pub(super) fn le_f64(b: &[u8], off: usize) -> f64 {
    f64::from_bits(le_u64(b, off))
}
