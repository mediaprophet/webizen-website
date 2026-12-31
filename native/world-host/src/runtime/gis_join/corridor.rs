// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! NSW / EcoPunk forest-to-town-outskirts corridor and dataset-driven placement generator.

use qualia_core_db::q42::m64_matter::M64StrataColumnRecord;
use qualia_geospatial::corridor::{CorridorKind, HermiteCorridorSegment, SplineControlPoint};

#[cfg(target_arch = "wasm32")]
use super::super::instances::InstanceState64;
use super::query::TILE_METRES;
use super::tile_ring::TileCoord;
#[cfg(not(target_arch = "wasm32"))]
use super::InstanceState64;

/// Multi-tile ecological and land-use zone along the Talbingo-Tumut corridor
/// (`data/ewm/datasets/corridor-gis-botany.q42`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CorridorZone {
    ForestCampsite,
    RiparianCreek,
    MontaneSlope,
    RoadCorridor,
    TownOutskirtsCommunityGrounds,
}

impl CorridorZone {
    pub const fn as_str(self) -> &'static str {
        match self {
            CorridorZone::ForestCampsite => "ForestCampsite",
            CorridorZone::RiparianCreek => "RiparianCreek",
            CorridorZone::MontaneSlope => "MontaneSlope",
            CorridorZone::RoadCorridor => "RoadCorridor",
            CorridorZone::TownOutskirtsCommunityGrounds => "TownOutskirtsCommunityGrounds",
        }
    }
}

/// Ecological stratum for dataset-driven placement and clearance rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EcologicalStratum {
    CanopyTree,
    SubcanopyTree,
    Shrub,
    GrassTussock,
    Fauna,
}

/// ALA/SVTM occurrence-weighted species entry for a corridor tile.
#[derive(Clone, Debug, PartialEq)]
pub struct SpeciesWeight {
    pub species_slug: &'static str,
    pub stratum: EcologicalStratum,
    pub ala_weight: f32,
}

/// Cleared oval paddock, gravel loop, and shelter pad layout at the
/// Town-Outskirts Community Grounds destination tile.
#[derive(Clone, Debug, PartialEq)]
pub struct CommunityGroundsFeatures {
    pub cleared_oval_center_local: [f32; 2],
    pub cleared_oval_radius_m: f32,
    pub gravel_loop_inner_m: f32,
    pub gravel_loop_outer_m: f32,
    pub shelter_pad_local: [f32; 2],
    pub shelter_pad_radius_m: f32,
}

/// Dataset-driven profile for a 100 m corridor tile, derived from
/// `corridor-gis-botany.q42` and `nsw-ecopunk-sources.q42`.
#[derive(Clone, Debug, PartialEq)]
pub struct DatasetTileProfile {
    pub tile: TileCoord,
    pub zone: CorridorZone,
    pub dominant_pct: &'static str,
    pub mean_elevation_m: f32,
    pub mean_slope_deg: f32,
    /// Optional local Z coordinate (`0..100 m`) of the road centreline crossing this tile.
    pub road_centreline_z_local: Option<f32>,
    /// Half-width of the road carriageway in metres (kept clear of trees and shrubs).
    pub road_half_width_m: f32,
    /// Optional cleared paddock/oval + gravel loop + shelter pad specification.
    pub community_grounds: Option<CommunityGroundsFeatures>,
    /// Occurrence-weighted species list from ALA Biocache & NSW SVTM PCTs.
    pub species_weights: Vec<SpeciesWeight>,
}

/// Classify a tile along the Forest Campsite -> Country Road Corridor -> Town-Outskirts
/// Community Grounds transect.
pub fn classify_corridor_tile(tile: TileCoord) -> CorridorZone {
    match (tile.tx, tile.ty) {
        (0, 0) => CorridorZone::ForestCampsite,
        (1, 0) | (2, 0) => CorridorZone::RoadCorridor,
        (tx, 0) if tx >= 3 => CorridorZone::TownOutskirtsCommunityGrounds,
        (tx, ty) if tx <= 0 && ty >= 1 => CorridorZone::RiparianCreek,
        _ => CorridorZone::MontaneSlope,
    }
}

/// Build the dataset-backed [`DatasetTileProfile`] for `tile`, parameterized by
/// the real NSW FSDF / ALA Biocache / SVTM corridor descriptors in `corridor-gis-botany.q42`.
pub fn corridor_tile_profile(tile: TileCoord) -> DatasetTileProfile {
    let zone = classify_corridor_tile(tile);
    match zone {
        CorridorZone::ForestCampsite => DatasetTileProfile {
            tile,
            zone,
            dominant_pct: "pct-3376",
            mean_elevation_m: 442.0,
            mean_slope_deg: 6.5,
            road_centreline_z_local: Some(18.0),
            road_half_width_m: 4.5,
            community_grounds: None,
            species_weights: vec![
                SpeciesWeight { species_slug: "eucalyptus-viminalis", stratum: EcologicalStratum::CanopyTree, ala_weight: 0.34 },
                SpeciesWeight { species_slug: "eucalyptus-delegatensis", stratum: EcologicalStratum::CanopyTree, ala_weight: 0.20 },
                SpeciesWeight { species_slug: "acacia-dealbata", stratum: EcologicalStratum::SubcanopyTree, ala_weight: 0.32 },
                SpeciesWeight { species_slug: "dicksonia-antarctica", stratum: EcologicalStratum::Shrub, ala_weight: 0.14 },
                SpeciesWeight { species_slug: "poa-sieberiana", stratum: EcologicalStratum::GrassTussock, ala_weight: 0.45 },
                SpeciesWeight { species_slug: "lomandra-longifolia", stratum: EcologicalStratum::GrassTussock, ala_weight: 0.35 },
                SpeciesWeight { species_slug: "vombatus-ursinus", stratum: EcologicalStratum::Fauna, ala_weight: 0.40 },
                SpeciesWeight { species_slug: "macropus-giganteus", stratum: EcologicalStratum::Fauna, ala_weight: 0.35 },
            ],
        },
        CorridorZone::RiparianCreek => DatasetTileProfile {
            tile,
            zone,
            dominant_pct: "pct-3355",
            mean_elevation_m: 418.0,
            mean_slope_deg: 11.0,
            road_centreline_z_local: None,
            road_half_width_m: 0.0,
            community_grounds: None,
            species_weights: vec![
                SpeciesWeight { species_slug: "eucalyptus-viminalis", stratum: EcologicalStratum::CanopyTree, ala_weight: 0.42 },
                SpeciesWeight { species_slug: "acacia-dealbata", stratum: EcologicalStratum::SubcanopyTree, ala_weight: 0.38 },
                SpeciesWeight { species_slug: "dicksonia-antarctica", stratum: EcologicalStratum::Shrub, ala_weight: 0.45 },
                SpeciesWeight { species_slug: "lomandra-longifolia", stratum: EcologicalStratum::GrassTussock, ala_weight: 0.55 },
                SpeciesWeight { species_slug: "poa-sieberiana", stratum: EcologicalStratum::GrassTussock, ala_weight: 0.25 },
                SpeciesWeight { species_slug: "ornithorhynchus-anatinus", stratum: EcologicalStratum::Fauna, ala_weight: 0.30 },
                SpeciesWeight { species_slug: "wallabia-bicolor", stratum: EcologicalStratum::Fauna, ala_weight: 0.45 },
            ],
        },
        CorridorZone::RoadCorridor => DatasetTileProfile {
            tile,
            zone,
            dominant_pct: if tile.tx <= 1 { "pct-3376" } else { "pct-3373" },
            mean_elevation_m: if tile.tx <= 1 { 435.0 } else { 412.0 },
            mean_slope_deg: if tile.tx <= 1 { 8.0 } else { 5.5 },
            road_centreline_z_local: Some(50.0),
            road_half_width_m: 6.5,
            community_grounds: None,
            species_weights: vec![
                SpeciesWeight { species_slug: "eucalyptus-viminalis", stratum: EcologicalStratum::CanopyTree, ala_weight: 0.30 },
                SpeciesWeight { species_slug: "eucalyptus-blakelyi", stratum: EcologicalStratum::CanopyTree, ala_weight: 0.28 },
                SpeciesWeight { species_slug: "acacia-dealbata", stratum: EcologicalStratum::SubcanopyTree, ala_weight: 0.26 },
                SpeciesWeight { species_slug: "bursaria-spinosa", stratum: EcologicalStratum::Shrub, ala_weight: 0.24 },
                SpeciesWeight { species_slug: "themeda-triandra", stratum: EcologicalStratum::GrassTussock, ala_weight: 0.50 },
                SpeciesWeight { species_slug: "poa-sieberiana", stratum: EcologicalStratum::GrassTussock, ala_weight: 0.40 },
                SpeciesWeight { species_slug: "macropus-giganteus", stratum: EcologicalStratum::Fauna, ala_weight: 0.55 },
                SpeciesWeight { species_slug: "wallabia-bicolor", stratum: EcologicalStratum::Fauna, ala_weight: 0.30 },
            ],
        },
        CorridorZone::TownOutskirtsCommunityGrounds => DatasetTileProfile {
            tile,
            zone,
            dominant_pct: "pct-3373",
            mean_elevation_m: 396.0,
            mean_slope_deg: 2.0,
            road_centreline_z_local: Some(12.0),
            road_half_width_m: 5.0,
            community_grounds: Some(CommunityGroundsFeatures {
                cleared_oval_center_local: [54.0, 56.0],
                cleared_oval_radius_m: 26.0,
                gravel_loop_inner_m: 26.0,
                gravel_loop_outer_m: 32.0,
                shelter_pad_local: [20.0, 56.0],
                shelter_pad_radius_m: 8.0,
            }),
            species_weights: vec![
                SpeciesWeight { species_slug: "eucalyptus-blakelyi", stratum: EcologicalStratum::CanopyTree, ala_weight: 0.48 },
                SpeciesWeight { species_slug: "banksia-marginata", stratum: EcologicalStratum::Shrub, ala_weight: 0.32 },
                SpeciesWeight { species_slug: "bursaria-spinosa", stratum: EcologicalStratum::Shrub, ala_weight: 0.28 },
                SpeciesWeight { species_slug: "themeda-triandra", stratum: EcologicalStratum::GrassTussock, ala_weight: 0.60 },
                SpeciesWeight { species_slug: "lomandra-longifolia", stratum: EcologicalStratum::GrassTussock, ala_weight: 0.30 },
                SpeciesWeight { species_slug: "macropus-giganteus", stratum: EcologicalStratum::Fauna, ala_weight: 0.65 },
            ],
        },
        CorridorZone::MontaneSlope => DatasetTileProfile {
            tile,
            zone,
            dominant_pct: "pct-3391",
            mean_elevation_m: 488.0,
            mean_slope_deg: 22.5,
            road_centreline_z_local: None,
            road_half_width_m: 0.0,
            community_grounds: None,
            species_weights: vec![
                SpeciesWeight { species_slug: "eucalyptus-pauciflora", stratum: EcologicalStratum::CanopyTree, ala_weight: 0.52 },
                SpeciesWeight { species_slug: "acacia-dealbata", stratum: EcologicalStratum::SubcanopyTree, ala_weight: 0.30 },
                SpeciesWeight { species_slug: "banksia-marginata", stratum: EcologicalStratum::Shrub, ala_weight: 0.22 },
                SpeciesWeight { species_slug: "poa-sieberiana", stratum: EcologicalStratum::GrassTussock, ala_weight: 0.55 },
                SpeciesWeight { species_slug: "lomandra-longifolia", stratum: EcologicalStratum::GrassTussock, ala_weight: 0.25 },
                SpeciesWeight { species_slug: "vombatus-ursinus", stratum: EcologicalStratum::Fauna, ala_weight: 0.35 },
                SpeciesWeight { species_slug: "phascolarctos-cinereus", stratum: EcologicalStratum::Fauna, ala_weight: 0.15 },
            ],
        },
    }
}

/// Deterministic placement emitted by [`generate_tile_placements`].
#[derive(Clone, Debug, PartialEq)]
pub struct TileInstancePlacement {
    pub species_slug: &'static str,
    pub stratum: EcologicalStratum,
    pub world_pos: [f32; 3],
    pub slope_deg: f32,
    pub state64: InstanceState64,
}

#[inline]
fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[inline]
fn unit_f32(state: &mut u64) -> f32 {
    let bits = splitmix64(state) >> 40;
    (bits as f32) * (1.0 / ((1u32 << 24) as f32))
}

fn tile_seed(tile: TileCoord, seed: u64) -> u64 {
    let tx = (tile.tx as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let ty = (tile.ty as i64 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let zm = (tile.zoom as u64).wrapping_mul(0x94d0_49bb_1331_11eb);
    seed ^ tx ^ ty.rotate_left(19) ^ zm.rotate_left(41)
}

fn pick_weighted_species<'a>(
    candidates: &[&'a SpeciesWeight],
    rng: &mut u64,
) -> Option<&'a SpeciesWeight> {
    let total: f32 = candidates.iter().map(|s| s.ala_weight.max(0.01)).sum();
    if total <= 0.0 || candidates.is_empty() {
        return None;
    }
    let mut target = unit_f32(rng) * total;
    for &cand in candidates {
        let w = cand.ala_weight.max(0.01);
        if target <= w {
            return Some(cand);
        }
        target -= w;
    }
    candidates.last().copied()
}

fn is_position_clear_for_stratum(
    lx: f32,
    lz: f32,
    stratum: EcologicalStratum,
    profile: &DatasetTileProfile,
) -> bool {
    // 1. Road centreline clearance
    if let Some(rz) = profile.road_centreline_z_local {
        let dist_road = (lz - rz).abs();
        let clearance = match stratum {
            EcologicalStratum::CanopyTree | EcologicalStratum::SubcanopyTree => {
                profile.road_half_width_m + 3.0
            }
            EcologicalStratum::Shrub => profile.road_half_width_m + 1.5,
            EcologicalStratum::GrassTussock => profile.road_half_width_m + 0.5,
            EcologicalStratum::Fauna => profile.road_half_width_m + 1.0,
        };
        if dist_road < clearance {
            return false;
        }
    }

    // 2. Community Grounds cleared oval paddock, gravel loop, and shelter pad
    if let Some(cg) = &profile.community_grounds {
        let dx_o = lx - cg.cleared_oval_center_local[0];
        let dz_o = lz - cg.cleared_oval_center_local[1];
        let dist_oval = (dx_o * dx_o + dz_o * dz_o).sqrt();

        let dx_s = lx - cg.shelter_pad_local[0];
        let dz_s = lz - cg.shelter_pad_local[1];
        let dist_shelter = (dx_s * dx_s + dz_s * dz_s).sqrt();

        match stratum {
            EcologicalStratum::CanopyTree | EcologicalStratum::SubcanopyTree => {
                if dist_oval < cg.gravel_loop_outer_m + 2.0
                    || dist_shelter < cg.shelter_pad_radius_m + 3.0
                {
                    return false;
                }
            }
            EcologicalStratum::Shrub => {
                if dist_oval < cg.gravel_loop_outer_m + 0.5
                    || dist_shelter < cg.shelter_pad_radius_m + 1.5
                {
                    return false;
                }
            }
            EcologicalStratum::GrassTussock => {
                // Keep gravel loop and shelter pad clear of tall tussocks;
                // allow mown/native grass verges outside gravel loop.
                if (dist_oval >= cg.gravel_loop_inner_m && dist_oval <= cg.gravel_loop_outer_m)
                    || dist_shelter < cg.shelter_pad_radius_m
                {
                    return false;
                }
            }
            EcologicalStratum::Fauna => {
                if dist_shelter < cg.shelter_pad_radius_m {
                    return false;
                }
            }
        }
    }

    // 3. Forest Campsite central camp clearing around (50, 50)
    if profile.zone == CorridorZone::ForestCampsite {
        let dx = lx - 50.0;
        let dz = lz - 50.0;
        let d = (dx * dx + dz * dz).sqrt();
        if matches!(
            stratum,
            EcologicalStratum::CanopyTree | EcologicalStratum::SubcanopyTree
        ) && d < 12.0
        {
            return false;
        }
    }

    true
}

/// Deterministically generate location-appropriate [`InstanceState64`] placements
/// for a 100 m corridor tile (trees, long grasses/tussocks, shrubs, and fauna),
/// respecting road centreline and Community Grounds clearings.
pub fn generate_tile_placements(
    tile: TileCoord,
    profile: &DatasetTileProfile,
    seed: u64,
) -> Vec<TileInstancePlacement> {
    let mut rng = tile_seed(tile, seed);
    let (ox, oz) = tile.world_origin_xz();

    let (tree_budget, shrub_budget, grass_budget, fauna_budget) = match profile.zone {
        CorridorZone::ForestCampsite => (24usize, 14usize, 36usize, 4usize),
        CorridorZone::RiparianCreek => (26usize, 20usize, 42usize, 4usize),
        CorridorZone::MontaneSlope => (28usize, 14usize, 34usize, 3usize),
        CorridorZone::RoadCorridor => (16usize, 12usize, 32usize, 4usize),
        CorridorZone::TownOutskirtsCommunityGrounds => (12usize, 10usize, 28usize, 4usize),
    };

    let tree_species: Vec<&SpeciesWeight> = profile
        .species_weights
        .iter()
        .filter(|s| {
            matches!(
                s.stratum,
                EcologicalStratum::CanopyTree | EcologicalStratum::SubcanopyTree
            )
        })
        .collect();
    let shrub_species: Vec<&SpeciesWeight> = profile
        .species_weights
        .iter()
        .filter(|s| s.stratum == EcologicalStratum::Shrub)
        .collect();
    let grass_species: Vec<&SpeciesWeight> = profile
        .species_weights
        .iter()
        .filter(|s| s.stratum == EcologicalStratum::GrassTussock)
        .collect();
    let fauna_species: Vec<&SpeciesWeight> = profile
        .species_weights
        .iter()
        .filter(|s| s.stratum == EcologicalStratum::Fauna)
        .collect();

    let mut out = Vec::with_capacity(tree_budget + shrub_budget + grass_budget + fauna_budget);

    let strata_plans: [(usize, &[&SpeciesWeight]); 4] = [
        (tree_budget, &tree_species),
        (shrub_budget, &shrub_species),
        (grass_budget, &grass_species),
        (fauna_budget, &fauna_species),
    ];

    for (budget, candidates) in strata_plans {
        if candidates.is_empty() || budget == 0 {
            continue;
        }
        let mut placed = 0usize;
        let max_attempts = budget * 6;
        for _ in 0..max_attempts {
            if placed >= budget {
                break;
            }
            let Some(chosen) = pick_weighted_species(candidates, &mut rng) else {
                break;
            };
            let lx = 4.0 + unit_f32(&mut rng) * (TILE_METRES - 8.0);
            let lz = 4.0 + unit_f32(&mut rng) * (TILE_METRES - 8.0);
            if !is_position_clear_for_stratum(lx, lz, chosen.stratum, profile) {
                continue;
            }

            let inst_seed = splitmix64(&mut rng);
            let age = 0.25 + 0.75 * unit_f32(&mut rng);
            let height_scale = 0.8 + 0.45 * unit_f32(&mut rng);
            let site_vigor = 0.85 + 0.30 * unit_f32(&mut rng);
            let wind_stress = (profile.mean_slope_deg / 45.0).clamp(0.05, 0.75);
            let state64 = InstanceState64::new(
                inst_seed,
                age,
                height_scale,
                site_vigor,
                [wind_stress, 0.12, 0.08, 0.05],
            );

            // Simple deterministic elevation estimate along tile slope.
            let slope_tan = profile.mean_slope_deg.to_radians().tan();
            let elev_y = profile.mean_elevation_m + (lx - 50.0) * slope_tan * 0.25;

            out.push(TileInstancePlacement {
                species_slug: chosen.species_slug,
                stratum: chosen.stratum,
                world_pos: [ox + lx, elev_y, oz + lz],
                slope_deg: profile.mean_slope_deg,
                state64,
            });
            placed += 1;
        }
    }

    out
}

/// Build an upstream `qualia_geospatial::HermiteCorridorSegment` for a corridor tile's road.
pub fn build_tile_road_corridor_segment(
    tile: TileCoord,
    profile: &DatasetTileProfile,
) -> Option<HermiteCorridorSegment> {
    let rz_local = profile.road_centreline_z_local?;
    let (ox, oz) = tile.world_origin_xz();
    let elev_mm = (profile.mean_elevation_m * 1000.0).round() as i32;
    let z_mm = (f64::from(oz) + f64::from(rz_local)) * 1000.0;
    let x0_mm = f64::from(ox) * 1000.0;
    let len_mm = f64::from(TILE_METRES) * 1000.0;
    Some(HermiteCorridorSegment {
        p0: SplineControlPoint { pos_xy_mm: [x0_mm, z_mm], elevation_mm: elev_mm, tangent_xy: [len_mm, 0.0] },
        p1: SplineControlPoint { pos_xy_mm: [x0_mm + len_mm, z_mm], elevation_mm: elev_mm, tangent_xy: [len_mm, 0.0] },
        kind: CorridorKind::Road {
            width_mm: (profile.road_half_width_m * 2_000.0).round().max(1000.0) as u32,
            crown_height_mm: 150,
        },
    })
}

/// Sample a `HermiteCorridorSegment` point `([x_m, z_m], elev_m)` at parameter `t` in `[0, 1]`.
pub fn sample_corridor_world_point(seg: &HermiteCorridorSegment, t: f64) -> ([f64; 2], f64) {
    let ([x_mm, z_mm], elev_mm) = seg.sample_centerline(t.clamp(0.0, 1.0));
    ([x_mm * 0.001, z_mm * 0.001], elev_mm * 0.001)
}

/// Conform a real `M64StrataColumnRecord` against `seg`, returning
/// `(surface_elev_m, surface_fluid_depth_mm, layer0_compaction_pct, modified)`.
pub fn conform_corridor_strata_column(
    seg: &HermiteCorridorSegment,
    x_m: f64,
    z_m: f64,
    base_elev_m: f64,
) -> (f64, u16, u8, bool) {
    let mut rec = M64StrataColumnRecord::default();
    rec.surface_elevation_mm = (base_elev_m * 1000.0).round() as i32;
    let modified = seg.conform_strata_column(x_m * 1000.0, z_m * 1000.0, &mut rec);
    (
        f64::from(rec.surface_elevation_mm) * 0.001,
        rec.surface_fluid_depth_mm,
        rec.layer_compaction_pct[0],
        modified,
    )
}
