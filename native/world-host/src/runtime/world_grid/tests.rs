// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for GPU CDLOD quadtree (`webizen-render::geo_viewport`), dynamic Cotter DEM seam
//! `< 0.05 m`, 4 distinct regional packs, 150-zone `plenum-world-index` routing, and world-grid ABI.

use super::super::epistemic_grid::EpistemicConfidence;
use super::super::plenum_world::{
    m64_crc32c, PlenumWorld, WorldPos64, M64_CONTAINER_MAGIC, M64_MODE_STRATA_COLUMN,
};
use super::clipmap::*;
use super::geo_cdlod::*;
use super::gpu_types::*;
use super::zone_routing::*;
use qualia_core_db::domains::geospatial::terrain::M64StrataCell;

#[test]
fn gpu_structs_and_m64_reserved_roundtrip() {
    assert_eq!(core::mem::size_of::<SoilSpectralProfileGpu>(), 64);
    assert_eq!(core::mem::size_of::<TileInstance64>(), 64);
    assert_eq!(core::mem::size_of::<M64StrataCell>(), 64);

    let mut cell = M64StrataCell::default();
    m64_write_hydro_geomech(&mut cell, 2.85, 7.5, -14.0);
    let (wt, rc, pw) = m64_read_hydro_geomech(&cell);
    assert!((wt - 2.85).abs() < 1e-6);
    assert!((rc - 7.5).abs() < 1e-6);
    assert!((pw - (-14.0)).abs() < 1e-6);
}

#[test]
fn antisymmetric_seam_conservation_exact() {
    for grain in [0.05_f32, 0.25, 0.5, 0.78, 0.95] {
        for sharp in [0.15_f32, 0.22, 0.35, 0.65, 0.90] {
            let w_ab: f32 = seam_blend_weight_cpu(0.0, 1, 4, sharp, grain);
            let w_ba: f32 = seam_blend_weight_cpu(0.0, 4, 1, sharp, grain);
            assert!(
                ((1.0_f32 - w_ab) - w_ba).abs() < 1e-5,
                "seam conservation mismatch: w_ab={w_ab}, w_ba={w_ba}"
            );
        }
    }
}

#[test]
fn wgsl_passes_real_prism_parse_and_ir_validation() {
    use qualia_core_db::semantic_instruments::wgsl_bridge::{
        reference_qinst_capsules, validate_qinst_capsule_wgsl, WgslValidationSummary,
    };

    let validate_with_prism = |wgsl_src: &str, entry_point: &str| -> Result<WgslValidationSummary, String> {
        let mut spec = reference_qinst_capsules()
            .into_iter()
            .next()
            .expect("reference qinst capsule template");
        spec.wesl_source = wgsl_src.to_string();
        spec.entrypoint.wesl_module_path = "package::world_host_shader_audit".into();
        spec.entrypoint.wgsl_entry_point = entry_point.to_string();
        validate_qinst_capsule_wgsl(&spec).map_err(|e| e.to_string())
    };

    for (label, shader_src, entry) in [
        ("MESH_WGSL", qualia_core_db::shaders::viewport::MESH_WGSL, "vertex_main"),
        ("MESH_WEBGL2_FAST_WGSL", qualia_core_db::shaders::viewport::MESH_WEBGL2_FAST_WGSL, "vertex_main"),
        ("HOLOGRAPHIC_WGSL", qualia_core_db::shaders::HOLOGRAPHIC_WGSL, "vertex_main"),
        ("WATER_SURFACE_WGSL", qualia_core_db::shaders::viewport::WATER_SURFACE_WGSL, "vertex_main"),
        ("SKY_WGSL", qualia_core_db::shaders::viewport::SKY_WGSL, "vertex_main"),
        ("INDIRECT_CULL_WGSL", qualia_core_db::shaders::viewport::INDIRECT_CULL_WGSL, "main"),
    ] {
        let rep = validate_with_prism(shader_src, entry)
            .unwrap_or_else(|e| panic!("{label} failed prism WGSL validation: {e}"));
        assert!(rep.prism_validated, "{label} must be prism_validated");
    }

    assert!(validate_with_prism("@vertex fn broken( -> vec4<f32> {}", "broken").is_err());
    assert!(validate_with_prism(
        "@vertex fn bad_types() -> @builtin(position) vec4<f32> { let x: f32 = vec2<f32>(1.0, 2.0); return vec4<f32>(x); }",
        "bad_types",
    )
    .is_err());
}

#[test]
fn cold_boot_30cm_grid_cell_synthesizes_unit_normals() {
    let cell = synthesize_cold_boot_grid_cell_mesh([0.0, 0.03, 0.01, 0.04]);
    assert_eq!(cell.indices, [0, 2, 1, 1, 2, 3]);
    assert!((cell.positions[1][0] - cell.positions[0][0] - ATOMIC_CELL_SIZE_M).abs() < 1e-6);
    let n = cell.normals[0];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    assert!((len - 1.0).abs() < 1e-5);
    assert!(n[1] > 0.9);
}

#[test]
fn five_ring_toroidal_clipmap_snaps_on_2x_cell_boundaries_and_lazily_queues_morphology() {
    let mut clip = ToroidalClipmapState::new();
    let mut plenum = PlenumWorld::new(WorldPos64::new(0.0, 0.0, 0.0));
    let boot_sum = clip.update_camera_with_plenum(10.0, 10.0, 1.8, &plenum);
    assert_eq!(boot_sum.active_ring_mask, 0b1_1111);
    assert!(boot_sum.ring0_morphology_active);
    assert!(boot_sum.cdlod_nodes_selected > 0);
    assert!(boot_sum.cdlod_mesh_triangles > 0);
    assert_eq!(boot_sum.active_terrain_pipeline, "portal_terrain_wgsl");
    assert_eq!(boot_sum.active_morphology_instances, 0);
    assert!(boot_sum.newly_queued_archetypes.is_empty());

    for ring in &clip.rings {
        assert_eq!(ring.gpu_cdlod_delegated, ring.ring_index > 0);
        let snap = 2.0 * (ring.cell_size_m as f64);
        let rem_x = (ring.snapped_origin_xz[0] / snap).fract().abs();
        let rem_z = (ring.snapped_origin_xz[1] / snap).fract().abs();
        assert!(rem_x < 1e-6 || (1.0 - rem_x) < 1e-6);
        assert!(rem_z < 1e-6 || (1.0 - rem_z) < 1e-6);
    }

    let high_sum = clip.update_camera_origin(10.0, 10.0, 180.0);
    assert!(!high_sum.ring0_morphology_active);
    assert_eq!(high_sum.active_ring_mask & 1, 0);

    let total = 64 + 64 + 256 * 64;
    let mut raw = vec![0u8; total];
    raw[0..4].copy_from_slice(&M64_CONTAINER_MAGIC);
    raw[4..8].copy_from_slice(&2u32.to_le_bytes());
    raw[8..16].copy_from_slice(&64u64.to_le_bytes());
    raw[16..24].copy_from_slice(&(total as u64).to_le_bytes());
    raw[24..28].copy_from_slice(&(-35.3240_f32).to_le_bytes());
    raw[28..32].copy_from_slice(&148.9480_f32.to_le_bytes());
    raw[36..40].copy_from_slice(&1.0_f32.to_le_bytes());
    raw[40..48].copy_from_slice(&64u64.to_le_bytes());
    raw[48..56].copy_from_slice(&1u64.to_le_bytes());
    let mut hdr_in = Vec::with_capacity(60);
    hdr_in.extend_from_slice(&raw[0..56]);
    hdr_in.extend_from_slice(&raw[60..64]);
    raw[56..60].copy_from_slice(&m64_crc32c(&hdr_in).to_le_bytes());
    {
        let row = &mut raw[64..128];
        row[24..32].copy_from_slice(&128u64.to_le_bytes());
        row[32..36].copy_from_slice(&((256 * 64) as u32).to_le_bytes());
        row[36..40].copy_from_slice(&256u32.to_le_bytes());
        row[40..44].copy_from_slice(&7844u32.to_le_bytes());
        row[46] = M64_MODE_STRATA_COLUMN;
        let crc = m64_crc32c(&row[..60]).to_le_bytes();
        row[60..64].copy_from_slice(&crc);
    }
    for i in 0..256 {
        let rec = &mut raw[128 + i * 64..128 + (i + 1) * 64];
        rec[0..4].copy_from_slice(&500i32.to_le_bytes());
        rec[6..8].copy_from_slice(&450u16.to_le_bytes());
        rec[8..10].copy_from_slice(&520i16.to_le_bytes());
        rec[52..54].copy_from_slice(&35u16.to_le_bytes());
        let crc = m64_crc32c(&rec[..60]).to_le_bytes();
        rec[60..64].copy_from_slice(&crc);
    }
    plenum
        .mount_m64_bytes("riffle-patch", [-20.0, -20.0], [20.0, 20.0], &raw)
        .unwrap();

    let near_sum = clip.update_camera_with_plenum(0.0, 0.0, 2.0, &plenum);
    assert_eq!(
        near_sum.dominant_epistemic_confidence,
        Some(EpistemicConfidence::SurveyedLidar)
    );
    assert!(near_sum.active_morphology_instances > 0);
    assert!(near_sum
        .newly_queued_archetypes
        .contains(&"water-surface-riffle".to_string()));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn geo_viewport_cdlod_8_cotter_dem_tiles_seam_under_5cm_and_sky_limb() {
    let repo_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tiles_dir = repo_root.join("data/ewm/datasets/regional-packs/cotter/world-tiles");
    let catalog_raw = std::fs::read(repo_root.join("data/ewm/gis/cotter-dem-tiles.json"))
        .expect("read cotter-dem-tiles.json");
    let tile_specs = parse_dem_tile_catalog_json(&catalog_raw).expect("valid DEM tile catalog");
    let mut ctrl = GeoViewportCdlodController::new("cotter");

    for spec in &tile_specs {
        let p = tiles_dir.join(format!("{}.f32", spec.tile_id));
        let raw = std::fs::read(&p)
            .unwrap_or_else(|e| panic!("failed reading {}: {e}", p.display()));
        let rec = DemTileRecord::from_f32_le_bytes(
            &spec.tile_id,
            spec.grid_ij,
            spec.origin_enu_m,
            spec.spacing_m,
            spec.grid_side,
            &raw,
        )
        .expect("valid Cotter 251x251 f32 tile");
        let seam = ctrl.mount_dem_tile(rec).expect("seam < 0.05 m");
        assert!(seam < MAX_DEM_EDGE_SEAM_DELTA_M, "seam {seam} >= 0.05 m");
    }
    assert_eq!(ctrl.tiles.len(), 8);
    assert!(ctrl.max_seam_delta_m < MAX_DEM_EDGE_SEAM_DELTA_M);

    let (nx, nz) = ctrl
        .register_composite_into_locomotion()
        .expect("composite 8-tile DEM mounts into locomotion");
    assert_eq!(nx, 1001);
    assert_eq!(nz, 501);
    let h0 = super::super::locomotion::sample_active_dem_height(0.0, 0.0)
        .expect("Cotter origin inside composite DEM");
    let h0_inner = super::super::locomotion::cotter_natural_height(0.0, 0.0);
    assert!(
        h0.is_finite() && (h0 - h0_inner).abs() < 0.15,
        "Cotter origin DEM {h0} diverged from inner river channel {h0_inner}"
    );
    let h_bank = super::super::locomotion::sample_active_dem_height(-22.0, 28.0)
        .expect("Cotter camp bank inside composite DEM");
    assert!(h_bank.is_finite() && h_bank > 0.0 && h_bank < 20.0, "unexpected bank {h_bank}");
    let h_outer = super::super::locomotion::sample_active_dem_height(1200.0, 0.0)
        .expect("Cotter outer ridge inside composite DEM");
    assert!(h_outer.is_finite() && h_outer > 20.0 && h_outer < 400.0, "unexpected outer ridge {h_outer}");

    let summary = ctrl.update_frame([0.0, h_bank + 2.0, 0.0], h_bank + 2.0, [0.35, 0.86, 0.37]);
    assert!(summary.cdlod_nodes_selected > 0);
    assert!(summary.cdlod_mesh_triangles > 0);
    assert_eq!(summary.active_terrain_pipeline, "portal_terrain_wgsl");
    assert_eq!(ctrl.last_selected_cdlod_nodes().len(), summary.cdlod_nodes_selected);
    assert!(ctrl.last_limb_uniforms().cam_from_center_and_alt_m[3] > 0.0);
    assert!(summary.limb_zenith_transmittance[2] > 0.5);
    assert!(ctrl.evaluate_first_vertex_cpu([0, 0]).is_some());
    let (grid, gw, gh, _min_xz, _max_xz, nodes) = ctrl
        .build_cdlod_quadtree_heightfield_grid(65)
        .expect("CDLOD quadtree heightfield grid");
    assert_eq!((gw, gh, grid.len()), (65, 65, 65 * 65));
    assert_eq!(nodes, summary.cdlod_nodes_selected);

    // Verify fail-closed seam rejection when an adjacent tile has a 0.25 m step discontinuity
    let mut bad_ctrl = GeoViewportCdlodController::new("seam-check");
    let t_west = DemTileRecord {
        tile_id: "w".into(),
        grid_ij: [0, 0],
        origin_enu_m: [0.0, 0.0],
        spacing_m: 4.0,
        grid_side: 4,
        heights_m: vec![10.0; 16],
    };
    let t_east_bad = DemTileRecord {
        tile_id: "e".into(),
        grid_ij: [1, 0],
        origin_enu_m: [12.0, 0.0],
        spacing_m: 4.0,
        grid_side: 4,
        heights_m: vec![10.25; 16],
    };
    bad_ctrl.mount_dem_tile(t_west).unwrap();
    assert!(bad_ctrl.mount_dem_tile(t_east_bad).is_err());

    // Mount Cotter PMTiles v3 curved vectors via locus-geospatial-codecs + webizen-render::geo_viewport
    let pm_path = repo_root.join("data/ewm/datasets/regional-packs/cotter/vectors.pmtiles");
    let pm_bytes = std::fs::read(&pm_path).expect("cotter vectors.pmtiles");
    let feat_cnt = ctrl
        .mount_pmtiles_v3_tile(
            &pm_bytes,
            14,
            14970,
            9912,
            COTTER_DATUM_LAT,
            COTTER_DATUM_LON,
            COTTER_DATUM_ALT_M,
            [0.0, 0.0, 0.0],
        )
        .expect("Cotter PMTiles v3 curved vector mount");
    assert!(feat_cnt > 0);
    assert!(!ctrl.curved_vector_vertices.is_empty());
    assert!(!ctrl.curved_vector_indices.is_empty());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn four_regional_packs_have_distinct_dem_sha256_and_elevation_profiles() {
    use locus_geospatial_codecs::{parse_landxml, parse_pmtiles_header};
    use sha2::{Digest, Sha256};
    use std::collections::BTreeSet;

    let repo_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let packs_root = repo_root.join("data/ewm/datasets/regional-packs");
    let index_raw = std::fs::read(packs_root.join("index.json")).expect("read regional-packs/index.json");
    let packs = parse_regional_packs_index_json(&index_raw).expect("valid regional-packs index");
    let mut dem_hashes = BTreeSet::new();
    let mut profiles = Vec::new();

    for pack in &packs {
        let dir = packs_root.join(&pack.pack_id);
        let dem_bytes = std::fs::read(dir.join("dem_1km.f32"))
            .unwrap_or_else(|e| panic!("missing dem_1km.f32 for {}: {e}", pack.pack_id));
        assert_eq!(dem_bytes.len(), 128 * 128 * 4);
        let sha: String = Sha256::digest(&dem_bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert!(
            dem_hashes.insert(sha.clone()),
            "duplicate DEM sha256 detected for {}",
            pack.pack_id
        );
        let heights: Vec<f32> = dem_bytes
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        let min_h = heights.iter().copied().fold(f32::INFINITY, f32::min);
        let max_h = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!(max_h > min_h + 25.0, "{} DEM cannot be flat", pack.pack_id);
        profiles.push((pack.pack_id.clone(), min_h, max_h));

        let pm = std::fs::read(dir.join("vectors.pmtiles")).expect("vectors.pmtiles");
        assert!(pm.len() >= 127 && pm.len() < 4 * 1024 * 1024);
        let hdr = parse_pmtiles_header(&pm).expect("valid PMTiles v3 header");
        assert!(hdr.addressed_tiles_count >= 2);

        let xml = std::fs::read_to_string(dir.join("contours.landxml")).expect("contours.landxml");
        let (_aligns, surfs) = parse_landxml(&xml);
        assert!(!surfs.is_empty());

        let slga_json: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join("slga_soil_horizons.json")).expect("slga json"),
        )
        .expect("parse slga json");
        assert_eq!(slga_json["horizon_count"].as_u64(), Some(6));
        let slga_cbor = std::fs::read(dir.join("slga_soil_horizons.cbor")).expect("slga cbor");
        assert!(slga_cbor.len() > 100);
    }

    assert_eq!(dem_hashes.len(), 4);
    // Verify authentic distinct Australian regional elevation profiles:
    // Sydney coastal (min ~0 m, max < 150 m) vs Omeo high country (min > 600 m, max > 1100 m)
    let profiles_ref = profiles.clone();
    let (_, syd_min, syd_max) = profiles_ref.iter().find(|p| p.0 == "sydney").unwrap();
    let (_, omeo_min, omeo_max) = profiles_ref.iter().find(|p| p.0 == "omeo-1834").unwrap();
    let (_, tal_min, tal_max) = profiles_ref.iter().find(|p| p.0 == "talbingo").unwrap();
    assert!(*syd_min <= 1.0 && *syd_max < 150.0);
    assert!(*omeo_min > 600.0 && *omeo_max > 1100.0);
    assert!(*tal_max > 1000.0 && (*tal_max - *tal_min) > 500.0);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn plenum_world_index_150_zones_route_to_genuine_wgs84_zero_talbingo_cotter_teleports() {
    let repo_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let packs_raw = std::fs::read(repo_root.join("data/ewm/datasets/regional-packs/index.json"))
        .expect("regional-packs/index.json");
    load_regional_packs_from_index_json(&packs_raw).expect("load regional packs");
    let yaml_text = std::fs::read_to_string(repo_root.join("data/ewm/plenum-world-index.q42.yaml"))
        .expect("plenum-world-index.q42.yaml");
    let zones = parse_plenum_zones_yaml(&yaml_text).expect("parse plenum-world-index.q42.yaml");
    assert_eq!(zones.len(), 150, "expected all 150 plenum-world-index zones");

    for (zid, lat, lon, alt) in &zones {
        let r = route_plenum_zone_wgs84(zid, zid, *lat, *lon, *alt);
        assert!(r.stays_in_terrestrial_world, "{zid} dumped out of terrestrial world");
        assert!((r.target_wgs84[0] - *lat).abs() < 1e-6);
        assert!((r.target_wgs84[1] - *lon).abs() < 1e-6);
        if r.distance_from_cotter_m > COTTER_LOCAL_MOSAIC_RADIUS_M {
            assert!(
                !r.uses_cotter_local_mosaic,
                "distant zone {zid} must not teleport into Cotter mosaic"
            );
            assert!(
                (r.local_enu_xz[0] - 18.5).abs() > 1e-3 || (r.local_enu_xz[1] - 22.0).abs() > 1e-3,
                "distant zone {zid} teleported to Cotter (18.5, 22.0)"
            );
        }
    }

    // Explicit checks for Talbingo, Omeo-1834, and Sydney
    let tal = route_plenum_zone_wgs84("talbingo-jounama", "Talbingo", -35.581, 148.301, 545.0);
    assert_eq!(tal.regional_pack_id, "talbingo");
    assert!(!tal.uses_cotter_local_mosaic);
    assert_eq!(tal.local_enu_xz, [0.0, 0.0]);
    assert!(tal.distance_from_cotter_m > 50_000.0);

    let omeo = route_plenum_zone_wgs84("omeo-1834", "Omeo 1834", -37.100, 147.596, 685.0);
    assert_eq!(omeo.regional_pack_id, "omeo-1834");
    assert!(!omeo.uses_cotter_local_mosaic);

    let syd = route_plenum_zone_wgs84("sydney-cbd", "Sydney Cove", -33.868, 151.209, 18.0);
    assert_eq!(syd.regional_pack_id, "sydney");
    assert!(!syd.uses_cotter_local_mosaic);

    // Return to Cotter from a non-Cotter region must route back to Cotter local mosaic
    let ret = route_plenum_zone_wgs84(
        "field-studio",
        "Field Studio & Camp",
        COTTER_DATUM_LAT,
        COTTER_DATUM_LON,
        COTTER_DATUM_ALT_M,
    );
    assert_eq!(ret.regional_pack_id, "cotter");
    assert!(ret.uses_cotter_local_mosaic);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn cotter_bend_roads_cartridge_verified_and_shd11_foliage_flags_contract() {
    use qualia_core_db::container_10d::{MaterialRecord, OpacityMode};
    use super::super::terrain_splats::{
        build_foliage_optical_metadata, foliage_scatter::FOLIAGE_COVERAGE_MASK_MODE,
        FoliagePresetKind,
    };

    let repo_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cartridge = std::fs::read_to_string(
        repo_root.join("data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml"),
    )
    .expect("cotter-field-study.cartridge.q42.yaml");
    assert!(cartridge.contains("id: \"cotter-roads\""));
    assert!(cartridge.contains("/intenteco/cotter-bend-terrain/dist/variants/cotter-bend-roads.10d"));
    assert!(cartridge.contains("627ad8f6a20b3e4661bbdda76530df081df02fc42a22880ab019323a15d03d1f"));

    let mut mat = MaterialRecord::legacy_default();
    let opt = build_foliage_optical_metadata(FoliagePresetKind::EucalyptCanopy, 0.18);
    assert!(opt.is_foliage);
    mat.wind_animated = opt.wind_sway_enabled;
    mat.double_sided = true;
    if opt.coverage_mode == FOLIAGE_COVERAGE_MASK_MODE && mat.opacity_mode == OpacityMode::Opaque {
        mat.opacity_mode = OpacityMode::Mask;
        mat.alpha_cutoff = opt.alpha_cutoff;
    }
    mat.subsurface_weight = mat.subsurface_weight.max(opt.translucency_gain);
    let flags_z = u32::from(mat.wind_animated) | (u32::from(mat.double_sided) << 1);
    assert!((flags_z & 1) != 0, "wind_animated bit 0 must be set for SHD-11");
    assert!((flags_z & 2) != 0, "double_sided bit 1 must be set for SHD-11");
    assert_eq!(mat.opacity_mode, OpacityMode::Mask);
    assert!(mat.subsurface_weight > 0.15);
}

#[cfg(all(not(target_arch = "wasm32"), feature = "qualia-runtime"))]
#[test]
fn environment_resolver_vibe_evaluates_all_five_functions_and_boot_probes() {
    let repo_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let vibe_src = std::fs::read_to_string(
        repo_root.join("data/ewm/ontologies/environment-resolver.vibe"),
    )
    .expect("read environment-resolver.vibe");
    let mut host = qualia_poet_host::PoetSnapshot::default();
    let probes = super::resolver_probes::evaluate_environment_resolver_probes(&mut host, &vibe_src);

    let near = probes.scale_near.expect("resolve_scale_level near");
    assert_eq!(near["level"], 0);
    assert_eq!(near["supports_excavation"], true);

    let far = probes.scale_clipmap.expect("resolve_scale_level clipmap");
    assert_eq!(far["level"], 3);
    assert_eq!(far["execution"], "toroidal-clipmap");

    let river = probes.river_tile.expect("resolve_neutral_tile_archetype river");
    assert_eq!(river["gpu_id"], 13);
    assert_eq!(river["neutral_grey"], true);

    let lake = probes.lake_tile.expect("resolve_neutral_tile_archetype lake");
    assert_eq!(lake["gpu_id"], 20);
    assert_eq!(
        lake["archetype_iri"],
        "https://ns.webcivics.net/base-tile/LakeShoreLittoralShelf"
    );

    let bay = probes.bay_tile.expect("resolve_neutral_tile_archetype bay");
    assert_eq!(bay["gpu_id"], 22);
    assert_eq!(
        bay["archetype_iri"],
        "https://ns.webcivics.net/base-tile/BayEstuarineMudflat"
    );

    let coast = probes.coast_tile.expect("resolve_neutral_tile_archetype coastline");
    assert_eq!(coast["gpu_id"], 24);
    assert_eq!(
        coast["archetype_iri"],
        "https://ns.webcivics.net/base-tile/CoastalHeadlandSeaCliff"
    );

    let emf = probes.coast_emf.expect("resolve_emf_surface coastline");
    assert_eq!(emf["gpu_profile_id"], 13);
    assert_eq!(
        emf["emf_profile_iri"],
        "https://ns.webcivics.net/emf-surface/ProfileCoastalBeachSand"
    );
    assert_eq!(emf["wet_film_active"], true);

    let social_ok = probes.social_gate_ok.expect("validate_social_patch_gate ok");
    assert_eq!(social_ok["admitted"], true);
    assert_eq!(social_ok["compactness_ok"], true);

    let social_bad = probes
        .social_gate_grief_blocked
        .expect("validate_social_patch_gate grief blocked");
    assert_eq!(social_bad["admitted"], false);
    assert_eq!(social_bad["compactness_ok"], false);

    let burrow = probes.burrow_gate.expect("validate_burrow_flood_gate");
    assert_eq!(burrow["viable"], true);
    assert_eq!(burrow["flood_risk"], false);
    assert!((burrow["clearance_m"].as_f64().unwrap() - 0.90).abs() < 1e-6);
}
