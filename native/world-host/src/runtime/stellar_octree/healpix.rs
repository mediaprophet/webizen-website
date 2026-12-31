// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Equal-area HEALPix NESTED tiling (Gorski et al. 2005), ICRF<->Galactic parsec
//! coordinate conversions, `StellarRecord`, and consent-gated HTTP 206 tile descriptors
//! for Gaia DR3 and NASA Exoplanet Archive streaming (`0` pre-consent external requests).

use crate::runtime::ocs_frames::{icrf_to_galactic_matrix, ra_dec_deg_to_icrf_unit};
use serde::{Deserialize, Serialize};
use vibe::cosmic::nested::compute_healpix_index;

/// Exact IAU 2012 parsec in metres.
pub const PARSEC_M: f64 = 3.085_677_581_491_367_3e16;
/// Exact IAU Julian light-year in metres.
pub const LIGHT_YEAR_M: f64 = 9.460_730_472_580_8e15;
/// Exact IAU astronomical unit in metres.
pub const AU_M: f64 = 149_597_870_700.0;
/// Distance from Sol to Sagittarius A* (Gravity Collaboration 2019, parsecs).
pub const SGR_A_STAR_DIST_PC: f64 = 8_178.0;
/// Distance from Sol to the Alpha Centauri barycenter (Gaia DR3, parsecs, ~4.367 ly).
pub const ALPHA_CENTAURI_DIST_PC: f64 = 1.339;
/// Default HEALPix order for Gaia DR3 / Exoplanet tile partitioning (nside=8, 768 tiles).
pub const DEFAULT_HEALPIX_ORDER: u8 = 3;
/// Compact tile payload budget (bytes) for HTTP 206 range descriptors.
pub const DEFAULT_TILE_SLICE_BYTES: u64 = 65_536;

/// Source catalog provenance for a star record in the octree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CatalogSource {
    SolAnchor,
    HygV42Boot,
    GaiaDr3Tile,
    NasaExoplanetArchive,
    GalacticCoreAnchor,
}

/// External catalog family for consent-gated HTTP 206 range streaming.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TileCatalogKind {
    GaiaDr3Healpix,
    NasaExoplanetSystems,
}

/// Immutable descriptor for a consent-gated HTTP 206 tile slice.
/// Zero network requests are emitted unless `TileStreamPolicy::external_consent_granted` is `true`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteTileDescriptor {
    pub catalog: TileCatalogKind,
    pub healpix_order: u8,
    pub healpix_pixel: u64,
    pub endpoint_url: String,
    pub byte_start: u64,
    pub byte_end: u64,
    pub consent_required: bool,
    #[serde(rename = "expected_sha256")]
    pub pinned_slice_digest: Option<String>,
}

/// Authorized HTTP 206 fetch plan returned only after explicit user consent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileFetchPlan {
    pub catalog: TileCatalogKind,
    pub url: String,
    pub range_header: String,
    pub healpix_order: u8,
    pub healpix_pixel: u64,
    pub byte_len: u64,
}

/// Zero-egress consent policy guarding all Gaia DR3 and NASA Exoplanet tile descriptors.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileStreamPolicy {
    pub external_consent_granted: bool,
    pub pre_consent_requests_blocked: u64,
    pub authorized_plans_emitted: u64,
    pub max_concurrent_tiles: usize,
}

impl Default for TileStreamPolicy {
    fn default() -> Self {
        Self {
            external_consent_granted: false,
            pre_consent_requests_blocked: 0,
            authorized_plans_emitted: 0,
            max_concurrent_tiles: 4,
        }
    }
}

impl TileStreamPolicy {
    /// Gate an HTTP 206 tile descriptor behind explicit user consent (`0` pre-consent requests).
    pub fn plan_fetch(&mut self, desc: &RemoteTileDescriptor) -> Option<TileFetchPlan> {
        if desc.consent_required && !self.external_consent_granted {
            self.pre_consent_requests_blocked = self.pre_consent_requests_blocked.saturating_add(1);
            return None;
        }
        if desc.byte_end < desc.byte_start {
            return None;
        }
        let range_header = format!("bytes={}-{}", desc.byte_start, desc.byte_end);
        self.authorized_plans_emitted = self.authorized_plans_emitted.saturating_add(1);
        Some(TileFetchPlan {
            catalog: desc.catalog,
            url: desc.endpoint_url.clone(),
            range_header,
            healpix_order: desc.healpix_order,
            healpix_pixel: desc.healpix_pixel,
            byte_len: (desc.byte_end - desc.byte_start).saturating_add(1),
        })
    }
}

/// Build a consent-gated Gaia DR3 HEALPix HTTP 206 tile descriptor (never fetched automatically).
pub fn gaia_dr3_tile_descriptor(order: u8, pixel: u64) -> RemoteTileDescriptor {
    let clamped_order = order.min(12);
    let pix = pixel % healpix_npix(clamped_order);
    let byte_start = pix.saturating_mul(DEFAULT_TILE_SLICE_BYTES);
    let byte_end = byte_start.saturating_add(DEFAULT_TILE_SLICE_BYTES - 1);
    RemoteTileDescriptor {
        catalog: TileCatalogKind::GaiaDr3Healpix,
        healpix_order: clamped_order,
        healpix_pixel: pix,
        endpoint_url: format!(
            "https://gea.esac.esa.int/tap-server/tap/sync?bundle=dr3-hpx-o{clamped_order}-p{pix}"
        ),
        byte_start,
        byte_end,
        consent_required: true,
        pinned_slice_digest: None,
    }
}

/// Build a consent-gated NASA Exoplanet Archive HTTP 206 tile descriptor.
pub fn nasa_exoplanet_tile_descriptor(order: u8, pixel: u64) -> RemoteTileDescriptor {
    let clamped_order = order.min(12);
    let pix = pixel % healpix_npix(clamped_order);
    let byte_start = pix.saturating_mul(DEFAULT_TILE_SLICE_BYTES);
    let byte_end = byte_start.saturating_add(DEFAULT_TILE_SLICE_BYTES - 1);
    RemoteTileDescriptor {
        catalog: TileCatalogKind::NasaExoplanetSystems,
        healpix_order: clamped_order,
        healpix_pixel: pix,
        endpoint_url: format!(
            "https://exoplanetarchive.ipac.caltech.edu/TAP/sync?tile=ps-hpx-o{clamped_order}-p{pix}"
        ),
        byte_start,
        byte_end,
        consent_required: true,
        pinned_slice_digest: None,
    }
}

/// Number of equal-area pixels at HEALPix order `k` (`12 * 4^k`).
#[inline]
pub const fn healpix_npix(order: u8) -> u64 {
    let shift = (order as u32) * 2;
    12_u64 << (if shift > 56 { 56 } else { shift })
}

#[inline]
fn morton_interleave_u32(mut x: u32, mut y: u32) -> u64 {
    let mut out = 0_u64;
    for bit in 0..16 {
        out |= (u64::from(x & 1)) << (bit * 2);
        out |= (u64::from(y & 1)) << (bit * 2 + 1);
        x >>= 1;
        y >>= 1;
    }
    out
}

/// Compute equal-area HEALPix NESTED pixel index (Gorski et al. 2005) for a unit ICRF vector.
pub fn icrf_unit_to_healpix_nest(icrf_unit: [f64; 3], order: u8) -> u64 {
    let k = order.min(12);
    let nside = 1_u64 << k;
    let nside_f = nside as f64;
    let len = (icrf_unit[0].powi(2) + icrf_unit[1].powi(2) + icrf_unit[2].powi(2)).sqrt();
    if !len.is_finite() || len <= 1e-12 {
        return 0;
    }
    let (x, y) = (icrf_unit[0] / len, icrf_unit[1] / len);
    let z = (icrf_unit[2] / len).clamp(-1.0, 1.0);
    let za = z.abs();
    let tt = y.atan2(x).rem_euclid(std::f64::consts::TAU) / std::f64::consts::FRAC_PI_2;
    let (face, ix, iy) = if za <= 2.0 / 3.0 {
        let temp1 = nside_f * (0.5 + tt);
        let temp2 = nside_f * z * 0.75;
        let jp = (temp1 - temp2).floor() as i64;
        let jm = (temp1 + temp2).floor() as i64;
        let (ifp, ifm) = (jp.div_euclid(nside as i64), jm.div_euclid(nside as i64));
        let face_num = if ifp == ifm {
            (ifp | 4) as u64
        } else if ifp < ifm {
            ifp.rem_euclid(4) as u64
        } else {
            (ifm.rem_euclid(4) + 8) as u64
        };
        (
            face_num % 12,
            jm.rem_euclid(nside as i64) as u32,
            ((nside as i64 - 1) - jp.rem_euclid(nside as i64)) as u32,
        )
    } else {
        let ntt = (tt.floor() as i64).clamp(0, 3);
        let tp = tt - ntt as f64;
        let tmp = nside_f * (3.0 * (1.0 - za)).max(0.0).sqrt();
        let jp = (tp * tmp).floor().min(nside_f - 1.0).max(0.0) as u32;
        let jm = ((1.0 - tp) * tmp).floor().min(nside_f - 1.0).max(0.0) as u32;
        let ns_m1 = (nside - 1) as u32;
        if z > 0.0 { (ntt as u64, ns_m1 - jm, ns_m1 - jp) } else { ((ntt + 8) as u64, jp, jm) }
    };
    face * (nside * nside) + morton_interleave_u32(ix, iy)
}

/// Cross-check coarse sector index reusing `vibe::cosmic::nested::compute_healpix_index`.
pub fn coarse_vibe_sector_id(icrf_unit: [f64; 3], nside: u64) -> u64 {
    compute_healpix_index(
        [
            (icrf_unit[0] * 1_000_000.0).round() as i64,
            (icrf_unit[1] * 1_000_000.0).round() as i64,
            (icrf_unit[2] * 1_000_000.0).round() as i64,
        ],
        nside,
    )
}

/// Convert J2000 `(ra_deg, dec_deg, dist_pc)` to exact ICRF Cartesian parsecs `(x_pc, y_pc, z_pc)`.
#[inline]
pub fn ra_dec_dist_to_icrf_pc(ra_deg: f64, dec_deg: f64, dist_pc: f64) -> [f64; 3] {
    let d = if dist_pc.is_finite() && dist_pc >= 0.0 { dist_pc } else { 0.0 };
    let u = ra_dec_deg_to_icrf_unit(ra_deg, dec_deg);
    [u[0] * d, u[1] * d, u[2] * d]
}

/// Rotate ICRF Cartesian parsecs into IAU Galactic Cartesian parsecs (reusing `qualia-geospatial`).
#[inline]
pub fn icrf_to_galactic_pc(icrf_pc: [f64; 3]) -> [f64; 3] {
    let r = icrf_to_galactic_matrix();
    [
        r[0][0] * icrf_pc[0] + r[0][1] * icrf_pc[1] + r[0][2] * icrf_pc[2],
        r[1][0] * icrf_pc[0] + r[1][1] * icrf_pc[1] + r[1][2] * icrf_pc[2],
        r[2][0] * icrf_pc[0] + r[2][1] * icrf_pc[1] + r[2][2] * icrf_pc[2],
    ]
}

/// Inverse rotation: IAU Galactic Cartesian parsecs back into J2000 ICRF Cartesian parsecs.
#[inline]
pub fn galactic_to_icrf_pc(gal_pc: [f64; 3]) -> [f64; 3] {
    let r = icrf_to_galactic_matrix();
    [
        r[0][0] * gal_pc[0] + r[1][0] * gal_pc[1] + r[2][0] * gal_pc[2],
        r[0][1] * gal_pc[0] + r[1][1] * gal_pc[1] + r[2][1] * gal_pc[2],
        r[0][2] * gal_pc[0] + r[1][2] * gal_pc[1] + r[2][2] * gal_pc[2],
    ]
}

/// Single 3D star-system record stored in real ICRF & Galactic parsec coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StellarRecord {
    pub id: String,
    pub hip_id: u32,
    pub name: String,
    pub constellation: String,
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub dist_pc: f64,
    pub pos_icrf_pc: [f64; 3],
    pub pos_galactic_pc: [f64; 3],
    pub visual_mag: f64,
    pub abs_mag: f64,
    pub bv_color: f64,
    pub healpix_nest_o3: u64,
    pub has_confirmed_exoplanets: bool,
    pub exoplanet_count: u16,
    pub source: CatalogSource,
}

impl StellarRecord {
    #[allow(clippy::too_many_arguments)]
    pub fn from_equatorial(
        id: impl Into<String>, hip_id: u32, name: impl Into<String>, constellation: impl Into<String>,
        ra_deg: f64, dec_deg: f64, dist_pc: f64, visual_mag: f64, bv_color: f64, source: CatalogSource,
    ) -> Self {
        let d = dist_pc.max(1.0e-6);
        let pos_icrf_pc = ra_dec_dist_to_icrf_pc(ra_deg, dec_deg, d);
        let u = ra_dec_deg_to_icrf_unit(ra_deg, dec_deg);
        Self {
            id: id.into(),
            hip_id,
            name: name.into(),
            constellation: constellation.into(),
            ra_deg,
            dec_deg,
            dist_pc: d,
            pos_icrf_pc,
            pos_galactic_pc: icrf_to_galactic_pc(pos_icrf_pc),
            visual_mag,
            abs_mag: visual_mag - 5.0 * (d / 10.0).log10(),
            bv_color,
            healpix_nest_o3: icrf_unit_to_healpix_nest(u, DEFAULT_HEALPIX_ORDER),
            has_confirmed_exoplanets: false,
            exoplanet_count: 0,
            source,
        }
    }
}

/// GPU-ready 48-byte instanced star record (`pos_rel_pc` computed in `f64` before `f32`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GpuStarInstance {
    pub pos_rel_pc: [f32; 3],
    pub angular_scale: f32,
    pub color_rgba: [f32; 4],
    pub apparent_mag: f32,
    pub hip_id: u32,
    /// Bit 0: real catalog star; Bit 1: exoplanet host; Bit 2: Milky Way volume; Bit 3: Sgr A*.
    pub flags: u32,
    pub _pad: u32,
}

/// Physical B-V color index to linear RGBA matching Ballesteros effective temperature.
pub fn bv_to_linear_rgba(bv: f64) -> [f32; 4] {
    let b = if bv.is_finite() { bv.clamp(-0.4, 2.0) } else { 0.0 };
    let t_k = 4600.0 * (1.0 / (0.92 * b + 1.7) + 1.0 / (0.92 * b + 0.62));
    let t = (t_k / 100.0).clamp(10.0, 400.0);
    let r = if t <= 66.0 { 1.0 } else { (329.698_727 * (t - 60.0).powf(-0.133_204_8) / 255.0).clamp(0.0, 1.0) };
    let g = if t <= 66.0 {
        ((99.470_803 * t.ln() - 161.119_568) / 255.0).clamp(0.0, 1.0)
    } else {
        (288.122_170 * (t - 60.0).powf(-0.075_514_8) / 255.0).clamp(0.0, 1.0)
    };
    let bl = if t >= 66.0 {
        1.0
    } else if t <= 19.0 {
        0.0
    } else {
        ((138.517_731 * (t - 10.0).ln() - 305.044_793) / 255.0).clamp(0.0, 1.0)
    };
    [r.powf(2.2) as f32, g.powf(2.2) as f32, bl.powf(2.2) as f32, 1.0]
}
