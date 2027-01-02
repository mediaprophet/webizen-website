//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Hydrate native content-addressed material dependencies before scene upload.

mod emf_rgba;
mod fetch;
mod probe;
#[cfg(test)]
mod tests;

pub(crate) use emf_rgba::{decode_emf_to_rgba, emf_rgba_conversions_count, EMF_MAGIC, EMF_MIME};
pub(super) use fetch::{
    fetch_catchment_textures_with_kingdoms, hydrate,
};
pub(crate) use fetch::{is_texture_resident, mark_texture_resident, unmark_texture_resident};
pub(crate) use probe::{collect_material_texture_refs, read_txvr_texture_hints};

use super::*;

#[derive(Clone, Deserialize)]
pub(crate) struct Texture {
    pub url: String,
    pub sha256: String,
    pub mime_type: String,
    pub role: u8,
    pub cutoff: Option<f32>,
}

/// Refuse silent neutral-map substitution using the actual native MAT1 and UV01 readers.
pub(super) fn verify_asset(
    id: &str,
    bytes: &[u8],
    textures: &[Texture],
    registry: &mut Vec<(String, qualia_core_db::container_10d::MaterialRecord)>,
) -> Result<usize, JsValue> {
    use qualia_core_db::container_10d as c;
    let (nm, nr) = match c::material_container_counts(bytes) {
        Ok(v) => v,
        Err(c::MaterialContainerError::Missing) => return Ok(0),
        Err(e) => return Err(err(format!("Asset {id} materials: {e:?}"))),
    };
    if nm > 4096 || nr > 4096 {
        return Err(err("Native material table exceeds host budget"));
    }
    let h = c::Container10dHeader::parse(bytes).map_err(err)?;
    let ds = c::parse_section_table(bytes, &h).map_err(err)?;
    let md = ds
        .iter()
        .find(|d| d.typ() == Some(c::SectionType::QuantizedMesh))
        .ok_or(err("Missing mesh section"))?;
    let start = md.byte_offset as usize;
    let end = start
        .checked_add(md.byte_length as usize)
        .filter(|e| *e <= bytes.len())
        .ok_or(err("Invalid mesh section bounds"))?;
    let (mesh, _) = c::mesh_section::parse_mesh_header(&bytes[start..end])
        .map_err(|e| err(format!("Mesh header: {e:?}")))?;
    let mut materials = vec![c::MaterialRecord::legacy_default(); nm];
    let mut ranges = vec![
        c::SubmeshRange {
            first_index: 0,
            index_count: 0,
            material_id: 0,
            semantic_id: 0
        };
        nr
    ];
    c::read_material_section_into(
        bytes,
        mesh.triangle_count
            .checked_mul(3)
            .ok_or(err("Mesh index overflow"))?,
        &mut materials,
        &mut ranges,
    )
    .map_err(|e| err(format!("Asset {id} MAT1: {e:?}")))?;
    for material in &materials {
        // QualiaPortal loads each organ from its own bytes. Cross-asset MAT1
        // integer ids are not a GPU merge: measured-gis DEM and authored
        // woodland both use producer id 1 with different records. Conflict
        // only inside one scene_id.
        if let Some((_, prior)) = registry
            .iter()
            .find(|(owner, prior)| owner == id && prior.id == material.id)
        {
            if prior != material {
                return Err(err(format!(
                    "Asset {id}: native material ID {} has different MAT1 records; reseal unique producer IDs before loading",
                    material.id
                )));
            }
        } else {
            registry.push((id.to_string(), *material));
        }
    }
    let used: BTreeSet<_> = ranges.iter().map(|r| r.material_id).collect();
    let mut referenced = 0;
    for m in materials.iter().filter(|m| used.contains(&m.id)) {
        let base_role = if m.opacity_mode == c::OpacityMode::Mask {
            3
        } else {
            0
        };
        for (digest, role) in [
            (m.base_color_texture, base_role),
            (m.normal_texture, 1),
            (m.metallic_roughness_texture, 2),
            (m.occlusion_texture, 2),
            (m.emissive_texture, 0),
            (m.stylized_ramp_texture, 0),
        ] {
            if digest == [0; 32] {
                continue;
            }
            let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
            if !textures.iter().any(|t| {
                t.sha256 == hex
                    && t.role == role
                    && (role != 3 || (t.cutoff.unwrap_or(0.5) - m.alpha_cutoff).abs() < 1e-6)
            }) {
                return Err(err(format!(
                    "Asset {id} material {} has no hydrated dependency for role {role}: {hex}",
                    m.id
                )));
            }
            referenced += 1;
        }
    }
    if referenced > 0 {
        if mesh.vertex_count > 1_048_576 {
            return Err(err("Textured asset exceeds tangent workspace budget"));
        }
        let mut uv = vec![[0.; 2]; mesh.vertex_count as usize];
        c::read_texture_coordinate_section_into(bytes, mesh.vertex_count as usize, &mut uv)
            .map_err(|e| {
                err(format!(
                    "Asset {id} requires valid vertex-aligned UV01: {e:?}"
                ))
            })?;
    }
    Ok(referenced)
}
