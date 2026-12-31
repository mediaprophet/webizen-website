// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Catchment Q42 placement/instrument extraction, road activation, and DEM re-grounding.

use super::super::catalog::SpeciesCatalogEntry;
use super::super::instances::{
    bury_rhizosphere_placement, snap_trunk_to_soil, InstanceState64, Placement,
};
use super::super::instruments::species::SpeciesCatalogEntry as InstrumentSpeciesEntry;
use super::super::knowledge::QuinIndex;
use super::super::locomotion::{terrain_height_at, catchment_normal_at, catchment_slope_rad_at};
use super::super::play::CatchmentPlacementRef;
use super::super::*;
use super::rdf::{
    qindex_number, qindex_pred_text, qindex_rel, qindex_text, qindex_u64, strip_angle_brackets,
};
use super::species_lod::{
    reground_placement_to_dem, species_tint, CatchmentTerrainSpec, CATCHMENT_ROADS_ID,
};
use super::{CATCHMENT_TERRAIN_LOD0_ID, CATCHMENT_TERRAIN_LOD1_ID, CATCHMENT_WATER_ID};
use std::collections::BTreeMap;

pub(super) fn build_instrument_entries(
    index: &QuinIndex,
    catalog_species: &[SpeciesCatalogEntry],
) -> Vec<InstrumentSpeciesEntry> {
    let mut instrument_entries = Vec::new();
    for sp in catalog_species {
        let catchment_zone = qindex_text(index, &sp.taxon_iri, "catchmentZone")
            .unwrap_or_else(|| sp.ecological_zone.clone());
        let locomotion_class = qindex_text(index, &sp.taxon_iri, "locomotionClass").unwrap_or_else(
            || {
                if sp.kingdom.eq_ignore_ascii_case("flora") {
                    "sessile_flora".into()
                } else {
                    "terrestrial_fauna".into()
                }
            },
        );
        let custodial_country = qindex_text(index, &sp.taxon_iri, "custodialCountry")
            .or_else(|| {
                qindex_pred_text(
                    index,
                    &sp.taxon_iri,
                    "https://localcontexts.org/ontology/tk-bc.ttl#custodial_country",
                )
            })
            .unwrap_or_default();
        let call_qac_url = qindex_text(index, &sp.taxon_iri, "callQacUrl");
        let mut entry = InstrumentSpeciesEntry::from_catalog_entry(
            sp,
            &catchment_zone,
            &locomotion_class,
            &custodial_country,
            call_qac_url.as_deref(),
        );
        if let Some(m) = qindex_text(index, &sp.taxon_iri, "mycorrhizalType") {
            if !m.is_empty() {
                entry.mycorrhizal_type = m;
            }
        }
        if let Some(sig) = qindex_text(index, &sp.taxon_iri, "rhizosphereSignaling") {
            if !sig.is_empty() {
                entry.rhizosphere_signaling = sig;
            }
        }
        if let Some(hz) = qindex_number(index, &sp.taxon_iri, "naturalSwayFreqHz") {
            if hz.is_finite() && hz > 0.0 {
                entry.natural_sway_freq_hz = hz as f32;
            }
        }
        if sp.kingdom.eq_ignore_ascii_case("flora") {
            use super::super::terrain_splats::FoliagePresetKind;
            let meta_hint = qindex_text(index, &sp.taxon_iri, "foliagePreset")
                .unwrap_or_else(|| sp.ecological_zone.clone())
                .to_ascii_lowercase();
            let preset = if meta_hint.contains("riparian") {
                FoliagePresetKind::RiparianCasuarina
            } else if meta_hint.contains("grass") || meta_hint.contains("tussock") {
                FoliagePresetKind::TussockGrass
            } else if meta_hint.contains("fern") {
                FoliagePresetKind::TreeFernFrond
            } else if meta_hint.contains("broadleaf") || meta_hint.contains("shrub") {
                FoliagePresetKind::RainforestBroadleaf
            } else {
                FoliagePresetKind::EucalyptCanopy
            };
            super::hmc_chunk_streamer::with_hmc_streamer_mut(|s| {
                s.register_slot_foliage_preset(&sp.slug, preset);
            });
        }
        for legacy_id in qindex_rel(index, &sp.taxon_iri, "replacesLegacyId") {
            let clean = strip_angle_brackets(&legacy_id).trim_matches('"');
            super::hmc_chunk_streamer::with_hmc_streamer_mut(|s| {
                s.legacy_policy.register_id(clean);
            });
        }
        instrument_entries.push(entry);
    }
    instrument_entries.sort_by(|a, b| a.slug.cmp(&b.slug));
    instrument_entries
}

pub(super) fn extract_catchment_placements(
    index: &QuinIndex,
    place_iri: &str,
) -> (BTreeMap<String, Vec<Placement>>, Vec<CatchmentPlacementRef>) {
    let mut placements_by_slug: BTreeMap<String, Vec<Placement>> = BTreeMap::new();
    let mut placement_refs: Vec<CatchmentPlacementRef> = Vec::new();
    for raw_p_iri in qindex_rel(index, place_iri, "hasPlacement") {
        let p_iri = strip_angle_brackets(&raw_p_iri);
        let Some(slug) = qindex_text(index, p_iri, "speciesSlug") else {
            continue;
        };
        let id = qindex_text(index, p_iri, "id").unwrap_or_default();
        let tx = qindex_number(index, p_iri, "translationX").unwrap_or(0.0);
        let tz = qindex_number(index, p_iri, "translationZ").unwrap_or(0.0);
        let authored_y = qindex_number(index, p_iri, "translationY").unwrap_or(0.0);
        let soil_y = terrain_height_at(tx, tz);
        let ty = if soil_y.is_finite() { soil_y } else { authored_y };
        let rx = qindex_number(index, p_iri, "rotationX").unwrap_or(0.0);
        let ry = qindex_number(index, p_iri, "rotationY").unwrap_or(0.0);
        let rz = qindex_number(index, p_iri, "rotationZ").unwrap_or(0.0);
        let rw = qindex_number(index, p_iri, "rotationW").unwrap_or(1.0);
        let q_norm = (rx * rx + ry * ry + rz * rz + rw * rw).sqrt();
        let rotation = if q_norm.is_finite() && q_norm > 1e-6 {
            [rx / q_norm, ry / q_norm, rz / q_norm, rw / q_norm]
        } else {
            [0.0, 0.0, 0.0, 1.0]
        };
        let sx = qindex_number(index, p_iri, "scaleX").unwrap_or(1.0);
        let sy = qindex_number(index, p_iri, "scaleY").unwrap_or(1.0);
        let sz = qindex_number(index, p_iri, "scaleZ").unwrap_or(1.0);
        let seed = qindex_u64(index, p_iri, "seed").unwrap_or(1);
        let age = qindex_number(index, p_iri, "ontogeneticAgeNorm").unwrap_or(0.8) as f32;
        let hs = qindex_number(index, p_iri, "heightScale").unwrap_or(1.0) as f32;
        let sv = qindex_number(index, p_iri, "siteVigor").unwrap_or(1.0) as f32;
        let sw = qindex_number(index, p_iri, "stressWind").unwrap_or(0.1) as f32;

        let placement = Placement {
            id: id.clone(),
            translation: [tx, ty, tz],
            rotation,
            scale: [sx, sy, sz],
        };
        placements_by_slug
            .entry(slug.clone())
            .or_default()
            .push(placement);
        placement_refs.push(CatchmentPlacementRef {
            id,
            slug,
            pos: [tx as f32, ty as f32, tz as f32],
            state64: InstanceState64::new(seed, age, hs, sv, [sw, 0.08, 0.08, 0.08]),
        });
    }
    (placements_by_slug, placement_refs)
}

pub(super) fn populate_scene_assets(
    scene_assets: &mut Vec<Asset>,
    terrain_spec: &CatchmentTerrainSpec,
    catalog_species: &[SpeciesCatalogEntry],
    placements_by_slug: &BTreeMap<String, Vec<Placement>>,
) {
    let mut upsert_scene_asset = |asset: Asset| {
        if let Some(existing) = scene_assets.iter_mut().find(|a| a.id == asset.id) {
            *existing = asset;
        } else {
            scene_assets.push(asset);
        }
    };
    upsert_scene_asset(Asset {
        id: CATCHMENT_TERRAIN_LOD0_ID.into(),
        url: terrain_spec.lod0_url.clone(),
        colour: [1.0, 1.0, 1.0, 1.0],
        sha256: terrain_spec.lod0_sha256.clone(),
        placements: Vec::new(),
    });
    upsert_scene_asset(Asset {
        id: CATCHMENT_TERRAIN_LOD1_ID.into(),
        url: terrain_spec.lod1_url.clone(),
        colour: [1.0, 1.0, 1.0, 1.0],
        sha256: terrain_spec.lod1_sha256.clone(),
        placements: Vec::new(),
    });
    if !terrain_spec.roads_url.trim().is_empty() {
        upsert_scene_asset(Asset {
            id: CATCHMENT_ROADS_ID.into(),
            url: terrain_spec.roads_url.clone(),
            colour: [1.0, 1.0, 1.0, 1.0],
            sha256: terrain_spec.roads_sha256.clone(),
            placements: Vec::new(),
        });
    }
    upsert_scene_asset(Asset {
        id: CATCHMENT_WATER_ID.into(),
        url: terrain_spec.water_url.clone(),
        colour: [0.18, 0.42, 0.50, 1.0],
        sha256: terrain_spec.water_sha256.clone(),
        placements: Vec::new(),
    });

    for sp in catalog_species {
        let is_flora = sp.kingdom.eq_ignore_ascii_case("flora");
        let mut colour = species_tint(&sp.kingdom, false);
        if is_flora {
            let preset = super::hmc_chunk_streamer::with_hmc_streamer(|s| {
                s.foliage_preset_for(&sp.slug)
            });
            let optical = super::super::terrain_splats::build_foliage_optical_metadata(preset, 0.14);
            if optical.is_foliage {
                colour[0] = (colour[0] * 0.65 + optical.prospect_d_refl_6band[3] * 1.4).clamp(0.05, 1.0);
                colour[1] = (colour[1] * 0.65 + optical.prospect_d_refl_6band[2] * 1.4).clamp(0.05, 1.0);
                colour[2] = (colour[2] * 0.65 + optical.prospect_d_refl_6band[1] * 1.4).clamp(0.05, 1.0);
            }
        }
        let placements: Vec<Placement> = placements_by_slug
            .get(&sp.slug)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|p| {
                let dem_y = terrain_height_at(p.translation[0], p.translation[2]);
                if is_flora {
                    snap_trunk_to_soil(&p, dem_y)
                } else {
                    reground_placement_to_dem(p, dem_y)
                }
            })
            .collect();
        upsert_scene_asset(Asset {
            id: sp.slug.clone(),
            url: sp.url.clone(),
            colour,
            sha256: sp.sha256.clone(),
            placements: placements.clone(),
        });
        if let Some(ref rhizo) = sp.rhizosphere {
            let rhizo_placements: Vec<Placement> = placements
                .iter()
                .map(|p| {
                    let n = catchment_normal_at(p.translation[0], p.translation[2]);
                    let slope = catchment_slope_rad_at(p.translation[0], p.translation[2]);
                    bury_rhizosphere_placement(p, n, slope)
                })
                .collect();
            upsert_scene_asset(Asset {
                id: format!("{}-rhizosphere", sp.slug),
                url: rhizo.url.clone(),
                colour: species_tint(&sp.kingdom, true),
                sha256: rhizo.sha256.clone(),
                placements: rhizo_placements,
            });
        }
    }
}
