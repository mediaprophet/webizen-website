// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Pure-Rust unit tests for `world-gis-chunk`: real PMTiles v3 decode, ASPRS LAS/LAZ
//! header + point cloud decode, DEM hydrology solve, and fail-closed rejection paths.

use super::decode::*;
use locus_geospatial_codecs::{
    encode_las14_points, encode_laz_points, encode_mvt_tile, write_pmtiles_v3_zxy, Compression,
    Geometry, LasPoint, MvtFeature, MvtLayer, MvtTile, MvtValue, PmTilesWriteOptions, Point2D,
    Point3D, TileType, DEFAULT_MVT_EXTENT,
};

const GDA2020_MGA55_WKT: &str =
    "PROJCS[\"GDA2020 / MGA zone 55\",GEOGCS[\"GDA2020\",DATUM[\"GDA2020\"]]]";

#[test]
fn decodes_real_pmtiles_v3_tile_and_mvt_features() {
    let mvt = MvtTile {
        layers: vec![MvtLayer::new(
            "waterways",
            DEFAULT_MVT_EXTENT,
            vec![MvtFeature::new(
                Some(42),
                Geometry::LineString(vec![Point2D::new(16.0, 32.0), Point2D::new(256.0, 512.0)]),
                vec![("NAME".into(), MvtValue::String("Cotter River".into()))],
            )],
        )],
    };
    let pbf = encode_mvt_tile(&mvt).expect("encode MVT tile");
    let opts = PmTilesWriteOptions {
        tile_type: TileType::Mvt,
        internal_compression: Compression::Gzip,
        tile_compression: Compression::Gzip,
        min_zoom: 14,
        max_zoom: 14,
        bounds_wsen: [148.94, -35.33, 148.96, -35.32],
        center_lon_lat_zoom: (148.9516, -35.3250, 14),
        metadata_json: br#"{"name":"cotter-waterways"}"#.to_vec(),
        max_root_entries: 0,
    };
    let archive =
        write_pmtiles_v3_zxy(&[(14, 14970, 9912, pbf.clone())], &opts).expect("write PMTiles v3");

    let hit = decode_pmtiles_tile_impl(&archive, 14, 14970, 9912).expect("decode existing tile");
    assert!(hit.found);
    assert_eq!(hit.tile_type, "mvt");
    assert_eq!(hit.internal_compression, "gzip");
    assert_eq!(hit.tile_compression, "gzip");
    assert_eq!(hit.addressed_tiles_count, 1);
    assert_eq!(hit.mvt_layer_count, 1);
    assert_eq!(hit.mvt_feature_count, 1);
    assert_eq!(hit.payload_bytes, pbf);

    let miss = decode_pmtiles_tile_impl(&archive, 14, 1, 1).expect("miss returns found=false");
    assert!(!miss.found);
    assert_eq!(miss.byte_len, 0);

    // Fail-closed on truncated stub
    assert!(decode_pmtiles_tile_impl(b"PMTiles\x03short", 14, 14970, 9912).is_err());
}

#[test]
fn decodes_real_las14_and_laz_lidar_headers_and_points() {
    let pts = vec![
        LasPoint {
            position: Point3D {
                x: 677_100.25,
                y: 6_088_900.50,
                z: 492.125,
            },
            intensity: 1280,
            return_number: 1,
            number_of_returns: 1,
            classification: 2,
            ..Default::default()
        },
        LasPoint {
            position: Point3D {
                x: 677_104.75,
                y: 6_088_905.25,
                z: 501.625,
            },
            intensity: 2048,
            return_number: 1,
            number_of_returns: 2,
            classification: 5,
            ..Default::default()
        },
    ];

    let las_bytes = encode_las14_points(&pts, 6, Some(GDA2020_MGA55_WKT)).expect("encode LAS 1.4");
    let las_decoded = decode_lidar_points_impl(&las_bytes).expect("decode LAS 1.4");
    assert_eq!(las_decoded.version_major, 1);
    assert_eq!(las_decoded.version_minor, 4);
    assert_eq!(las_decoded.point_format, 6);
    assert!(!las_decoded.is_laz_compressed);
    assert_eq!(las_decoded.decoded_count, 2);
    assert_eq!(las_decoded.classifications, vec![2, 5]);
    assert!(las_decoded
        .crs_wkt
        .as_deref()
        .is_some_and(|w| w.contains("GDA2020")));

    let laz_bytes =
        encode_laz_points(&pts, 6, 32, Some(GDA2020_MGA55_WKT)).expect("encode LAZ 1.4");
    let laz_decoded = decode_lidar_points_impl(&laz_bytes).expect("decode LAZ 1.4");
    assert!(laz_decoded.is_laz_compressed);
    assert_eq!(laz_decoded.decoded_count, 2);
    assert!((laz_decoded.points_xyz[0][2] - 492.125).abs() < 1e-2);
    assert!((laz_decoded.points_xyz[1][2] - 501.625).abs() < 1e-2);

    // Fail-closed on corrupt header
    assert!(decode_lidar_points_impl(b"NOPE").is_err());
}

#[test]
fn solves_dem_hydrology_depression_fill_flow_and_lakes() {
    let w = 9usize;
    let h = 9usize;
    let mut dem = vec![10.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let dx = (x as f32 - 4.0).abs();
            // Open valley sloping south toward outlet (x=4, y=8) at 2.0 m elevation
            dem[y * w + x] = 2.0 + dx * 1.5 + ((h - 1 - y) as f32) * 0.8;
        }
    }
    // Carve an internal depression at (4, 3) to exercise priority-flood fill
    dem[3 * w + 4] = 1.0;

    let res = solve_dem_hydrology_impl(&dem, w, h, 4.0).expect("solve DEM hydrology");
    assert_eq!(res.conditioned_heights.len(), w * h);
    assert_eq!(res.flow_directions.len(), w * h);
    assert_eq!(res.flow_accumulation.len(), w * h);
    assert_eq!(res.water_depth.len(), w * h);
    assert!(res.conditioned_heights[3 * w + 4] > 1.0);
    assert!(res.max_accumulation > 5.0);
    assert!(res.submerged_cells >= 3);
    assert!(res.max_water_depth_m > 0.0);

    // Fail-closed on dimension mismatch and NaN
    assert!(solve_dem_hydrology_impl(&dem[..10], w, h, 4.0).is_err());
    let mut bad = dem.clone();
    bad[0] = f32::NAN;
    assert!(solve_dem_hydrology_impl(&bad, w, h, 4.0).is_err());
}

#[test]
fn reports_full_gis_chunk_capabilities() {
    let caps = chunk_capabilities_info();
    assert_eq!(caps.chunk, "gis");
    assert_eq!(caps.wasm_name, "webizen_gis_bg.wasm");
    assert!(caps.pmtiles_brotli);
    assert!(caps.pmtiles_zstd);
    assert!(caps.lidar_laz);
    assert!(caps.cog_geotiff);
    assert!(caps.geotiff_utf8_utf16_text);
    assert!(caps.jpeg2000_jp2);
    assert!(caps.landxml);
    assert!(caps.dem_hydrology);
}

#[test]
fn rejects_corrupt_mvt_protobuf_fail_closed() {
    let opts = PmTilesWriteOptions {
        tile_type: TileType::Mvt,
        internal_compression: Compression::Gzip,
        tile_compression: Compression::Gzip,
        min_zoom: 14,
        max_zoom: 14,
        bounds_wsen: [148.94, -35.33, 148.96, -35.32],
        center_lon_lat_zoom: (148.9516, -35.3250, 14),
        metadata_json: br#"{"name":"corrupt-mvt-test"}"#.to_vec(),
        max_root_entries: 0,
    };
    // Invalid truncated protobuf wire tag 0xFF 0xFF 0xFF inside MVT tile
    let corrupt_pbf = vec![0xFFu8, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    let archive = write_pmtiles_v3_zxy(&[(14, 14970, 9912, corrupt_pbf)], &opts)
        .expect("write PMTiles with corrupt MVT payload");
    let err = decode_pmtiles_tile_impl(&archive, 14, 14970, 9912).unwrap_err();
    assert!(err.contains("Corrupt MVT protobuf"), "unexpected error: {err}");
}

#[test]
fn inspects_valid_cog_geotiff_and_rejects_out_of_bounds_tiles() {
    use super::cog::inspect_cog_geotiff_impl;

    // Build a valid Classic Little-Endian COG with 1 IFD at offset 8, GeoKeys at offset 128,
    // and 1 tile payload at offset 160..192 (IFD precedes tile data => is_cog_layout == true).
    let mut tif = vec![0u8; 192];
    tif[0..2].copy_from_slice(b"II");
    tif[2..4].copy_from_slice(&42u16.to_le_bytes());
    tif[4..8].copy_from_slice(&8u32.to_le_bytes()); // IFD0 at offset 8

    let write_entry = |buf: &mut [u8], idx: usize, tag: u16, ftype: u16, count: u32, val: u32| {
        let p = 10 + idx * 12;
        buf[p..p + 2].copy_from_slice(&tag.to_le_bytes());
        buf[p + 2..p + 4].copy_from_slice(&ftype.to_le_bytes());
        buf[p + 4..p + 8].copy_from_slice(&count.to_le_bytes());
        buf[p + 8..p + 12].copy_from_slice(&val.to_le_bytes());
    };
    tif[8..10].copy_from_slice(&8u16.to_le_bytes()); // 8 IFD entries (10 + 96 + 4 = 110)
    write_entry(&mut tif, 0, 256, 4, 1, 256); // ImageWidth = 256
    write_entry(&mut tif, 1, 257, 4, 1, 256); // ImageLength = 256
    write_entry(&mut tif, 2, 258, 3, 1, 32); // BitsPerSample = 32
    write_entry(&mut tif, 3, 259, 3, 1, 8); // Compression = Deflate
    write_entry(&mut tif, 4, 322, 4, 1, 256); // TileWidth = 256
    write_entry(&mut tif, 5, 323, 4, 1, 256); // TileLength = 256
    write_entry(&mut tif, 6, 324, 4, 1, 160); // TileOffsets = [160]
    write_entry(&mut tif, 7, 325, 4, 1, 32); // TileByteCounts = [32]
    // Next IFD offset at 106..110 is 0

    let info = inspect_cog_geotiff_impl(&tif).expect("valid COG GeoTIFF");
    assert_eq!(info.byte_order, "little-endian");
    assert!(!info.is_bigtiff);
    assert!(info.is_cog_layout);
    assert_eq!(info.ifd_count, 1);
    assert_eq!(info.ifds[0].image_width, 256);
    assert_eq!(info.ifds[0].tile_width, 256);
    assert_eq!(info.ifds[0].tile_count, 1);
    assert_eq!(info.ifds[0].min_tile_offset, 160);

    // Out-of-bounds tile byte count MUST fail closed
    let mut bad = tif.clone();
    write_entry(&mut bad, 7, 325, 4, 1, 9999);
    assert!(inspect_cog_geotiff_impl(&bad).is_err());

    // Malformed count == 0 scalar TIFF IFD tag MUST fail closed without trapping
    let mut zero_count = tif.clone();
    write_entry(&mut zero_count, 0, 256, 4, 0, 0);
    let err_zero = inspect_cog_geotiff_impl(&zero_count).unwrap_err();
    assert!(err_zero.contains("empty TIFF IFD tag array"), "unexpected: {err_zero}");

    // Non-TIFF header MUST fail closed
    assert!(inspect_cog_geotiff_impl(b"NOT_A_TIFF").is_err());
}

#[test]
fn decodes_utf8_utf16_geotiff_jpeg2000_and_landxml() {
    use super::cog::inspect_cog_geotiff_impl;
    use super::raster_codecs::{
        decode_geotiff_tile_impl, decode_jpeg2000_impl, inspect_jpeg2000_impl,
        inspect_tiff_text_tag_utf8_utf16,
    };
    use locus_geospatial_codecs::geotiff::{encode_geotiff_cog, GeoKeyValue, GeoTiffMetadata};
    use locus_geospatial_codecs::jpeg2000::{encode_jp2, J2kEncodeOptions, Jp2ColorSpace};
    use locus_geospatial_codecs::tiff::{
        ByteOrder, CompressionScheme, ExtraTag, Photometric, Predictor, SampleFormat,
        TiffEncodeOptions, TiffFieldType,
    };

    let mut meta = GeoTiffMetadata::north_up(4326, true, 148.9, -35.3, 0.01, 0.01, Some(-9999.0));
    meta.geo_keys.insert(1026, GeoKeyValue::Text("Cotter — UTF-8/UTF-16".into()));
    let mut utf16_payload = vec![0xFFu8, 0xFEu8];
    for unit in "Tokyo 東京\0".encode_utf16() {
        utf16_payload.extend_from_slice(&unit.to_le_bytes());
    }
    let opts = TiffEncodeOptions {
        byte_order: ByteOrder::Little,
        bigtiff: false,
        width: 4,
        height: 4,
        samples_per_pixel: 1,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
        photometric: Photometric::BlackIsZero,
        compression: CompressionScheme::None,
        predictor: Predictor::None,
        tile_size: Some((4, 4)),
        extra_tags: vec![ExtraTag {
            tag: 270,
            field_type: TiffFieldType::Byte,
            count: utf16_payload.len() as u64,
            payload: utf16_payload,
        }],
    };
    let samples: Vec<u8> = (0..16).flat_map(|i| (480.0f32 + i as f32).to_le_bytes()).collect();
    let cog = encode_geotiff_cog(&samples, &[], &opts, &meta).expect("encode UTF-8/UTF-16 COG");
    let insp = inspect_cog_geotiff_impl(&cog).expect("inspect COG");
    assert!(insp.ifds[0].has_utf16_text_tag);
    assert!(insp.ifds[0].geo_text_citations.iter().any(|c| c.contains("Cotter")));
    let decoded = decode_geotiff_tile_impl(&cog, 0).expect("decode COG");
    assert_eq!(decoded.band0_f32.len(), 16);
    assert!(decoded.geotiff_citations.iter().any(|c| c.contains("Cotter")));
    let desc = inspect_tiff_text_tag_utf8_utf16(&cog, 270)
        .expect("read tag 270")
        .expect("present");
    assert!(desc.contains("Tokyo 東京"), "unexpected tag 270 text: {desc}");

    let jp2 = encode_jp2(
        &[120u8; 4 * 4 * 3],
        &J2kEncodeOptions {
            width: 4,
            height: 4,
            num_components: 3,
            bit_depth: 8,
            decomposition_levels: 1,
            color_space: Jp2ColorSpace::Srgb,
            ..Default::default()
        },
    )
    .expect("encode JP2");
    let jp2_info = inspect_jpeg2000_impl(&jp2).expect("inspect JP2");
    assert!(jp2_info.is_jp2_container && jp2_info.width == 4 && jp2_info.height == 4);
    let jp2_img = decode_jpeg2000_impl(&jp2, None).expect("decode JP2");
    assert_eq!(jp2_img.rgba8.len(), 4 * 4 * 4);

    let xml = br#"<LandXML><Surfaces><Surface name="G"><Definition surfType="TIN"><Pnts><P id="1">0 0 1</P><P id="2">1 0 1</P><P id="3">0 1 2</P></Pnts><Faces><F>1 2 3</F></Faces></Definition></Surface></Surfaces></LandXML>"#;
    let lx = decode_landxml_summary_impl(xml).expect("decode LandXML");
    assert_eq!((lx.surface_count, lx.total_vertices, lx.total_faces), (1, 3, 1));
    assert!(decode_landxml_summary_impl(b"<empty/>").is_err());
}
