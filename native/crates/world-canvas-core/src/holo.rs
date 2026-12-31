// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Verified `.10d` Holographic Phase-Space (`HOLO`, `0x0306`) validator and proxy lens builder.
//!
//! Aligned with `Aether/packages/qualia-host/src/holographic_viewport.rs`
//! (`Holographic10dViewportSpec`): exact `0x0306` kind check, 64-byte cache-line-aligned
//! header, strict `<= 32` raymarch step cap, finite ordered AABB bounds, and 12
//! outward-wound proxy lens triangles.

use crate::error::CoreError;
use qualia_core_db::container_10d::holographic_phase_section::{
    decode_holographic_phase_section_into, EulerianWavefieldRecord, HolographicPhaseError,
    HolographicPhaseHeader, HOLOGRAPHIC_MAX_RAYMARCH_STEPS, HOLOGRAPHIC_PHASE_HEADER_SIZE,
};
use qualia_core_db::container_10d::{
    TypedFieldRecord, TypedPayloadResolver, FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE,
    MANIFOLD_IDENTITY_V2_MAX_FIELDS,
};
use qualia_core_db::q42::m64_matter::M64HoloRecord;
use webizen_cartridge::sha256_hex;

/// Canonical MID2 field kind discriminant for Holographic Phase-Space (`HOLO`).
pub const HOLOGRAPHIC_FIELD_KIND: u16 = FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE;

const _: () = assert!(HOLOGRAPHIC_FIELD_KIND == 0x0306);
const _: () = assert!(HOLOGRAPHIC_PHASE_HEADER_SIZE == 64);
const _: () = assert!(core::mem::size_of::<HolographicPhaseHeader>() == 64);
const _: () = assert!(core::mem::align_of::<HolographicPhaseHeader>() == 64);
const _: () = assert!(HOLOGRAPHIC_MAX_RAYMARCH_STEPS == 32);

/// Maximum `M64HoloRecord` segments buffered per mounted `.10d` asset.
pub const MAX_MOUNTED_HOLO_SEGMENTS: usize = 256;
/// Maximum `EulerianWavefieldRecord` streamlines buffered per mounted `.10d` asset.
pub const MAX_MOUNTED_WAVEFIELDS: usize = 64;

/// Verified metadata for a mounted `.10d` container carrying a sole canonical `HOLO 0x0306` field.
#[derive(Clone, Debug, PartialEq)]
pub struct MountedHolo10d {
    pub asset_id: String,
    pub sha256_hex: String,
    pub byte_len: usize,
    pub header: HolographicPhaseHeader,
    pub segment_count: usize,
    pub wavefield_count: usize,
    pub proxy_lens_triangles: [[[f32; 3]; 3]; 12],
}

impl MountedHolo10d {
    /// Enforce the container's declared raymarch step cap (`<= 32`).
    pub fn check_raymarch_steps(&self, requested: u32) -> Result<u32, CoreError> {
        let max = u32::from(self.header.max_raymarch_steps);
        if requested > max {
            return Err(CoreError::HoloRaymarchBudgetExceeded { requested, max });
        }
        Ok(requested)
    }
}

/// Build twelve outward-facing triangles for the `HOLO` proxy bounding lens.
pub fn build_proxy_lens_triangles(header: &HolographicPhaseHeader) -> [[[f32; 3]; 3]; 12] {
    let [x, y, z] = header.proxy_aabb_min;
    let [u, v, w] = header.proxy_aabb_max;
    let corners = [
        [x, y, z],
        [u, y, z],
        [u, v, z],
        [x, v, z],
        [x, y, w],
        [u, y, w],
        [u, v, w],
        [x, v, w],
    ];
    [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [3, 7, 6],
        [3, 6, 2],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ]
    .map(|face| face.map(|index| corners[index]))
}

/// Validate a raw `HOLO` (`0x0306`) section payload directly (matching `Holographic10dViewportSpec::from_payload`).
pub fn validate_holo_payload(
    kind: u16,
    bytes: &[u8],
) -> Result<(HolographicPhaseHeader, usize, usize), CoreError> {
    if kind != HOLOGRAPHIC_FIELD_KIND {
        return Err(CoreError::HoloMissingSection);
    }
    let mut segments = [M64HoloRecord::default(); MAX_MOUNTED_HOLO_SEGMENTS];
    let mut wavefields = [EulerianWavefieldRecord {
        stream_velocity_m_s: [0.0; 3],
        vorticity_curl_rad_s: 0.0,
        bed_elevation_m: 0.0,
        water_depth_m: 0.0,
        fluid_density_kg_m3: 0.0,
        drag_coefficient_cd: 0.0,
        mode_amplitudes_f16: [0; 4],
        mode_wavenumbers_f16: [0; 4],
        mode_frequencies_f16: [0; 4],
        mode_directions_q8: [0; 4],
        record_crc32c: 0,
    }; MAX_MOUNTED_WAVEFIELDS];
    let (header, seg_count, wf_count) =
        decode_holographic_phase_section_into(bytes, &mut segments, &mut wavefields).map_err(
            |error| match error {
                HolographicPhaseError::RaymarchStepsExceeded { got, max } => {
                    CoreError::HoloRaymarchBudgetExceeded {
                        requested: u32::from(got),
                        max: u32::from(max),
                    }
                }
                other => CoreError::HoloPayload(format!("{other:?}")),
            },
        )?;
    if !(0..3).all(|axis| {
        let min = header.proxy_aabb_min[axis];
        let max = header.proxy_aabb_max[axis];
        min.is_finite() && max.is_finite() && min <= max
    }) {
        return Err(CoreError::HoloInvalidBounds);
    }
    Ok((header, seg_count, wf_count))
}

/// Validate a full `.10d` v2 container bytes slice via `TypedPayloadResolver` and enforce
/// a sole canonical `HOLO 0x0306` field, CRC-32C integrity, finite bounds, and raymarch cap.
pub fn validate_10d_holo_container(
    asset_id: impl Into<String>,
    container_bytes: &[u8],
) -> Result<MountedHolo10d, CoreError> {
    let mut scratch = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
    let mut out_fields = [TypedFieldRecord::default(); MANIFOLD_IDENTITY_V2_MAX_FIELDS];
    let resolver = TypedPayloadResolver::new(container_bytes, &[], &mut scratch, &mut out_fields)
        .map_err(|e| CoreError::HoloContainer(e.to_string()))?;

    let mut fields = resolver.payloads_of_kind(HOLOGRAPHIC_FIELD_KIND);
    let field = fields
        .next()
        .ok_or(CoreError::HoloMissingSection)?
        .map_err(|e| CoreError::HoloContainer(e.to_string()))?;
    if fields.next().is_some() {
        return Err(CoreError::HoloAmbiguousSection);
    }

    let (header, segment_count, wavefield_count) =
        validate_holo_payload(field.record.kind, field.bytes)?;
    let proxy_lens_triangles = build_proxy_lens_triangles(&header);
    Ok(MountedHolo10d {
        asset_id: asset_id.into(),
        sha256_hex: sha256_hex(container_bytes),
        byte_len: container_bytes.len(),
        header,
        segment_count,
        wavefield_count,
        proxy_lens_triangles,
    })
}
