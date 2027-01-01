//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Cartridge-backed PBR texture discovery, multi-kingdom role probing,
//! `.10d` `MAT1`/`TXVR` reference extraction, and PNG/JPEG/KTX2 magic detection.

use qualia_core_db::render::portal_load_10d::{read_10d_txvr_hints, TextureVariantHintRecord};
use std::collections::BTreeSet;

/// Detect encoded texture container MIME type from leading magic bytes.
pub(crate) fn detect_texture_mime(encoded: &[u8]) -> Option<&'static str> {
    if encoded.len() >= 8 && &encoded[..8] == b"\x89PNG\r\n\x1a\n" {
        Some("image/png")
    } else if encoded.len() >= 3 && encoded[..3] == [0xff, 0xd8, 0xff] {
        Some("image/jpeg")
    } else if encoded.len() >= 12 && &encoded[..12] == b"\xabKTX 20\xbb\r\n\x1a\n" {
        Some("image/ktx2")
    } else if encoded.len() >= 8 && &encoded[..8] == super::EMF_MAGIC {
        Some(super::EMF_MIME)
    } else {
        None
    }
}

/// Read `.10d` `TXVR` (`0x0412`) texture variant hint records when present.
pub(crate) fn read_txvr_texture_hints(bytes: &[u8]) -> Vec<TextureVariantHintRecord> {
    read_10d_txvr_hints(bytes)
}

/// Extract all non-zero content-addressed PBR texture references `(sha256, role, cutoff)`
/// declared in a `.10d` container's `MAT1` section.
pub(crate) fn collect_material_texture_refs(bytes: &[u8]) -> Vec<([u8; 32], u8, f32)> {
    collect_material_texture_refs_with_txvr(bytes)
        .into_iter()
        .map(|(digest, role, cutoff, _)| (digest, role, cutoff))
        .collect()
}

/// Extract all non-zero content-addressed PBR texture references `(sha256, role, cutoff, has_txvr)`
/// declared in a `.10d` container's `MAT1` section, consulting `TXVR` (`0x0412`) hints.
pub(crate) fn collect_material_texture_refs_with_txvr(
    bytes: &[u8],
) -> Vec<([u8; 32], u8, f32, bool)> {
    use qualia_core_db::container_10d as c;
    let Ok((nm, nr)) = c::material_container_counts(bytes) else {
        return Vec::new();
    };
    if nm == 0 || nm > 4096 || nr > 4096 {
        return Vec::new();
    }
    let Ok(h) = c::Container10dHeader::parse(bytes) else {
        return Vec::new();
    };
    let Ok(ds) = c::parse_section_table(bytes, &h) else {
        return Vec::new();
    };
    let Some(md) = ds
        .iter()
        .find(|d| d.typ() == Some(c::SectionType::QuantizedMesh))
    else {
        return Vec::new();
    };
    let start = md.byte_offset as usize;
    let Some(end) = start
        .checked_add(md.byte_length as usize)
        .filter(|e| *e <= bytes.len())
    else {
        return Vec::new();
    };
    let Ok((mesh, _)) = c::mesh_section::parse_mesh_header(&bytes[start..end]) else {
        return Vec::new();
    };
    let Some(index_count) = mesh.triangle_count.checked_mul(3) else {
        return Vec::new();
    };
    let mut materials = vec![c::MaterialRecord::legacy_default(); nm];
    let mut ranges = vec![
        c::SubmeshRange {
            first_index: 0,
            index_count: 0,
            material_id: 0,
            semantic_id: 0,
        };
        nr
    ];
    if c::read_material_section_into(bytes, index_count, &mut materials, &mut ranges).is_err() {
        return Vec::new();
    }
    let txvr_hints = read_txvr_texture_hints(bytes);
    let has_txvr = !txvr_hints.is_empty();
    let used: BTreeSet<_> = ranges.iter().map(|r| r.material_id).collect();
    let mut out = Vec::new();
    let mut seen: BTreeSet<([u8; 32], u8)> = BTreeSet::new();
    for (mat_idx, m) in materials.iter().enumerate().filter(|(_, m)| used.contains(&m.id)) {
        let base_role = if m.opacity_mode == c::OpacityMode::Mask {
            3
        } else {
            0
        };
        let txvr_cutoff = txvr_hints
            .iter()
            .find(|hint| hint.material_index as usize == mat_idx && hint.alpha_cutoff_unorm8 > 0)
            .map(|hint| hint.alpha_cutoff_unorm8 as f32 / 255.0);
        let cutoff = if let Some(hint_c) = txvr_cutoff {
            hint_c
        } else if m.alpha_cutoff.is_finite() && (0.0..=1.0).contains(&m.alpha_cutoff) {
            m.alpha_cutoff
        } else {
            0.5
        };
        for (digest, role) in [
            (m.base_color_texture, base_role),
            (m.normal_texture, 1),
            (m.metallic_roughness_texture, 2),
            (m.occlusion_texture, 2),
            (m.emissive_texture, 0),
            (m.stylized_ramp_texture, 0),
        ] {
            if digest == [0u8; 32] {
                continue;
            }
            if seen.insert((digest, role)) {
                out.push((digest, role, cutoff, has_txvr));
            }
        }
    }
    out
}

/// Extract the `<slug>` segment preceding `/dist/` in `/intenteco/<slug>/dist/...`
/// or `/poiesis/<slug>/dist/...`.
pub(crate) fn extract_slug_from_asset_url(raw_url: &str) -> Option<String> {
    let norm = super::super::stream::canonicalize_catalog_asset_path(raw_url);
    let dist_pos = norm.find("/dist/")?;
    let before_dist = &norm[..dist_pos];
    let slug = before_dist.rsplit('/').next()?.trim();
    if slug.is_empty() {
        None
    } else {
        Some(slug.to_ascii_lowercase())
    }
}

fn push_unique(out: &mut Vec<String>, candidate: String) {
    if !candidate.is_empty() && !out.iter().any(|existing| existing == &candidate) {
        out.push(candidate);
    }
}

fn role_suffix(role: u8) -> &'static str {
    match role {
        1 => "normal",
        2 => "orm",
        _ => "albedo",
    }
}

/// Infer a biosphere/domain kingdom hint from explicit metadata or logical asset URL.
fn infer_kingdom_hint(url: &str, explicit_kingdom: Option<&str>) -> Option<&'static str> {
    if let Some(k) = explicit_kingdom.map(|v| v.trim().to_ascii_lowercase()) {
        match k.as_str() {
            "fauna" => return Some("fauna"),
            "fungi" | "funga" => return Some("fungi"),
            "lichen" => return Some("lichen"),
            "bryophyte" | "moss" => return Some("bryophyte"),
            "kelp" | "chromista" | "aquatic_macrophyte" => return Some("kelp"),
            "flora" | "plantae" => return Some("flora"),
            "poiesis" | "made-world" => return Some("poiesis"),
            _ => {}
        }
    }
    let lower = url.to_ascii_lowercase();
    if lower.contains("/poiesis/") {
        Some("poiesis")
    } else if lower.contains("/fauna/") {
        Some("fauna")
    } else if lower.contains("fungi")
        || lower.contains("sporocarp")
        || lower.contains("mycelium")
        || lower.contains("mycena")
        || lower.contains("omphalotus")
        || lower.contains("amanita")
    {
        Some("fungi")
    } else if lower.contains("lichen")
        || lower.contains("thallus")
        || lower.contains("xanthoparmelia")
    {
        Some("lichen")
    } else if lower.contains("bryophyte")
        || lower.contains("sphagnum")
        || lower.contains("-moss")
    {
        Some("bryophyte")
    } else if lower.contains("kelp")
        || lower.contains("macrocystis")
        || lower.contains("ecklonia")
        || lower.contains("frond")
    {
        Some("kelp")
    } else {
        None
    }
}

/// Resolve ordered candidate texture URLs for `digest`:
/// 1. Mounted `CartridgeAssetRegistry` digest entries (`cotter-field-study.cartridge.q42.yaml`).
/// 2. Metadata/role-aware multi-kingdom probe across `flora`, `fungi` (`sporocarp-*`,
///    `mycelium-*`), `lichen` (`thallus-*`), `bryophyte`, `kelp` (`frond-*`), `poiesis`
///    (`surface-*`), and `foliage-*` / `bark-*` with both `.ktx2` and `.png` extensions.
pub(crate) fn candidate_texture_urls_for_asset(
    digest: &[u8; 32],
    asset_url: Option<&str>,
    kingdom: Option<&str>,
    role: u8,
    prefer_ktx2: bool,
) -> Vec<String> {
    let mut candidates = crate::runtime::cartridge_texture_candidates(digest);
    if !candidates.is_empty() {
        return candidates;
    }

    let Some(raw_url) = asset_url else {
        return candidates;
    };
    let norm_url = super::super::stream::canonicalize_catalog_asset_path(raw_url);
    let url = norm_url.as_str();
    let Some(dist_pos) = url.find("/dist/") else {
        return candidates;
    };

    let kingdom_hint = infer_kingdom_hint(url, kingdom);
    if kingdom_hint == Some("fauna") {
        return candidates;
    }

    let dist_root = &url[..dist_pos + 6];
    let repo_root = &url[..dist_pos + 1];
    let suffix = role_suffix(role);
    let exts: [&str; 2] = if prefer_ktx2 || url.contains(".ktx2") {
        ["ktx2", "png"]
    } else {
        ["png", "ktx2"]
    };

    let (dist_stems, preview_stems): (&[&str], &[&str]) = match kingdom_hint {
        Some("poiesis") => (&["surface", "foliage"], &[]),
        Some("fungi") => (&["sporocarp", "mycelium", "foliage"], &["sporocarp", "bark"]),
        Some("lichen") => (&["thallus", "foliage"], &["thallus", "bark"]),
        Some("bryophyte") => (&["thallus", "foliage"], &["bark", "thallus"]),
        Some("kelp") => (&["frond", "foliage"], &["frond", "bark"]),
        Some("flora") => (&["foliage"], &["bark"]),
        _ => (
            &["foliage", "sporocarp", "mycelium", "thallus", "frond", "surface"],
            &["bark"],
        ),
    };

    for stem in dist_stems {
        for ext in exts {
            push_unique(&mut candidates, format!("{dist_root}{stem}-{suffix}.{ext}"));
        }
    }
    for stem in preview_stems {
        for ext in exts {
            push_unique(
                &mut candidates,
                format!("{repo_root}previews/{stem}-{suffix}.{ext}"),
            );
        }
    }

    candidates
}
