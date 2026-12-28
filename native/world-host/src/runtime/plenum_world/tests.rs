// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Unit tests for FloatingOrigin, SpatialZoneRegistry, `.m64` decoder, and Four-Stratum clock.

use super::super::plenum_actor::SocialTrustPrincipal;
use super::live_singleton::reset_live_plenum_for_test;
use super::m64_types::m64_header_crc_covering_flags;
use super::*;

fn build_test_m64_container(
    version: u32,
    width: usize,
    height: usize,
    datum_base_m: f32,
    cell_fn: impl Fn(usize, usize) -> (i32, u16, [i16; 2], u16),
) -> Vec<u8> {
    if version == 3 {
        let chunks_x = width.div_ceil(64);
        let chunks_y = height.div_ceil(64);
        let chunks = chunks_x * chunks_y;
        let header_bytes = 192usize;
        let dir_bytes = chunks * 64;
        let payload_start = header_bytes + dir_bytes;
        let total_bytes = payload_start + chunks * 4096 * 64;
        let mut buf = vec![0u8; total_bytes];

        let origin_lat = -35.3240_f64;
        let origin_lon = 148.9480_f64;
        let origin_elev_mm = (datum_base_m * 1000.0).round() as i32;

        buf[0..4].copy_from_slice(&M64_CONTAINER_MAGIC);
        buf[4..8].copy_from_slice(&3u32.to_le_bytes());
        buf[8..16].copy_from_slice(&(header_bytes as u64).to_le_bytes());
        buf[16..24].copy_from_slice(&(total_bytes as u64).to_le_bytes());
        buf[24..28].copy_from_slice(&(origin_lat as f32).to_le_bytes());
        buf[28..32].copy_from_slice(&(origin_lon as f32).to_le_bytes());
        buf[32..36].copy_from_slice(&((origin_elev_mm as f32) / 1000.0).to_le_bytes());
        buf[36..40].copy_from_slice(&1.0_f32.to_le_bytes());
        buf[40..48].copy_from_slice(&(header_bytes as u64).to_le_bytes());
        buf[48..56].copy_from_slice(&(chunks as u64).to_le_bytes());
        buf[60..64].copy_from_slice(&0u32.to_le_bytes());
        let h_crc = m64_header_crc_covering_flags(&buf[0..64]);
        buf[56..60].copy_from_slice(&h_crc.to_le_bytes());

        {
            let grm = &mut buf[64..192];
            grm[0..4].copy_from_slice(&M64_GRM3_MAGIC);
            grm[4..6].copy_from_slice(&1u16.to_le_bytes());
            grm[6..8].copy_from_slice(&128u16.to_le_bytes());
            grm[8..16].copy_from_slice(&(width as u64).to_le_bytes());
            grm[16..24].copy_from_slice(&(height as u64).to_le_bytes());
            grm[24..32].copy_from_slice(&origin_lat.to_bits().to_le_bytes());
            grm[32..40].copy_from_slice(&origin_lon.to_bits().to_le_bytes());
            grm[40..44].copy_from_slice(&origin_elev_mm.to_le_bytes());
            grm[44..48].copy_from_slice(&1000u32.to_le_bytes());
            grm[48..52].copy_from_slice(&2026.0_f32.to_bits().to_le_bytes());
            grm[52..56].copy_from_slice(&7844u32.to_le_bytes());
            grm[56..58].copy_from_slice(&5711u16.to_le_bytes());
            grm[58] = 1;
            grm[61] = 1;
            grm[68..72].copy_from_slice(&64u32.to_le_bytes());
            let total_recs = (chunks * 4096) as u64;
            grm[72..80].copy_from_slice(&total_recs.to_le_bytes());
            grm[80..88].copy_from_slice(&(chunks as u64).to_le_bytes());
            grm[88..96].copy_from_slice(&(total_recs * 64).to_le_bytes());
            let g_crc = m64_crc32c(&grm[..124]);
            grm[124..128].copy_from_slice(&g_crc.to_le_bytes());
        }

        for c in 0..chunks {
            let d_off = header_bytes + c * 64;
            let c_byte_off = payload_start + c * 4096 * 64;
            {
                let row = &mut buf[d_off..d_off + 64];
                row[24..32].copy_from_slice(&(c_byte_off as u64).to_le_bytes());
                row[32..36].copy_from_slice(&((4096 * 64) as u32).to_le_bytes());
                row[36..40].copy_from_slice(&4096u32.to_le_bytes());
                row[40..44].copy_from_slice(&7844u32.to_le_bytes());
                row[46] = M64_MODE_STRATA_COLUMN;
                row[47] = M64_CODEC_RAW;
                let r_crc = m64_crc32c(&row[..60]);
                row[60..64].copy_from_slice(&r_crc.to_le_bytes());
            }
            let cx = c % chunks_x;
            let cy = c / chunks_x;
            for r in 0..4096 {
                let ix = (cx * 64 + (r % 64)).min(width - 1);
                let iz = (cy * 64 + (r / 64)).min(height - 1);
                let (elev_mm, depth_mm, vel_xy, shear_kpa) = cell_fn(ix, iz);
                let rec_off = c_byte_off + r * 64;
                let rec = &mut buf[rec_off..rec_off + 64];
                rec[0..4].copy_from_slice(&elev_mm.to_le_bytes());
                rec[4..6].copy_from_slice(&1200u16.to_le_bytes());
                rec[6..8].copy_from_slice(&depth_mm.to_le_bytes());
                rec[8..10].copy_from_slice(&vel_xy[0].to_le_bytes());
                rec[10..12].copy_from_slice(&vel_xy[1].to_le_bytes());
                rec[28] = 1;
                rec[34] = 96;
                rec[52..54].copy_from_slice(&shear_kpa.to_le_bytes());
                let crc = m64_crc32c(&rec[..60]);
                rec[60..64].copy_from_slice(&crc.to_le_bytes());
            }
        }
        buf
    } else {
        let rec_count = width * height;
        let total_bytes = 64 + 64 + rec_count * 64;
        let mut buf = vec![0u8; total_bytes];
        buf[0..4].copy_from_slice(&M64_CONTAINER_MAGIC);
        buf[4..8].copy_from_slice(&version.to_le_bytes());
        buf[8..16].copy_from_slice(&64u64.to_le_bytes());
        buf[16..24].copy_from_slice(&(total_bytes as u64).to_le_bytes());
        buf[24..28].copy_from_slice(&(-35.3240_f32).to_le_bytes());
        buf[28..32].copy_from_slice(&148.9480_f32.to_le_bytes());
        buf[32..36].copy_from_slice(&datum_base_m.to_le_bytes());
        buf[36..40].copy_from_slice(&1.0_f32.to_le_bytes());
        buf[40..48].copy_from_slice(&64u64.to_le_bytes());
        buf[48..56].copy_from_slice(&1u64.to_le_bytes());
        let h_crc = m64_header_crc_covering_flags(&buf[0..64]);
        buf[56..60].copy_from_slice(&h_crc.to_le_bytes());

        {
            let row = &mut buf[64..128];
            row[24..32].copy_from_slice(&128u64.to_le_bytes());
            row[32..36].copy_from_slice(&((rec_count * 64) as u32).to_le_bytes());
            row[36..40].copy_from_slice(&(rec_count as u32).to_le_bytes());
            row[40..44].copy_from_slice(&4326u32.to_le_bytes());
            row[46] = M64_MODE_STRATA_COLUMN;
            row[47] = M64_CODEC_RAW;
            let r_crc = m64_crc32c(&row[..60]);
            row[60..64].copy_from_slice(&r_crc.to_le_bytes());
        }

        for iz in 0..height {
            for ix in 0..width {
                let idx = iz * width + ix;
                let (elev_mm, depth_mm, vel_xy, shear_kpa) = cell_fn(ix, iz);
                let rec = &mut buf[128 + idx * 64..128 + (idx + 1) * 64];
                rec[0..4].copy_from_slice(&elev_mm.to_le_bytes());
                rec[4..6].copy_from_slice(&900u16.to_le_bytes());
                rec[6..8].copy_from_slice(&depth_mm.to_le_bytes());
                rec[8..10].copy_from_slice(&vel_xy[0].to_le_bytes());
                rec[10..12].copy_from_slice(&vel_xy[1].to_le_bytes());
                rec[28] = 2;
                rec[34] = 120;
                rec[52..54].copy_from_slice(&shear_kpa.to_le_bytes());
                let crc = m64_crc32c(&rec[..60]);
                rec[60..64].copy_from_slice(&crc.to_le_bytes());
            }
        }
        buf
    }
}

#[test]
fn floating_origin_rebases_at_512m_snapped_to_128m_grid_with_exact_delta() {
    let mut fo = FloatingOrigin::new(WorldPos64::new(0.0, 0.0, 0.0), ScaleRegime::LocalEnu);
    assert!(fo.recenter_quantized_if_needed([511.0, 0.0]).is_none());

    let delta = fo
        .recenter_quantized_if_needed([515.0, 260.0])
        .expect("must rebase past 512 m");
    assert_eq!(delta.new_anchor.x, 512.0);
    assert_eq!(delta.new_anchor.z, 256.0);
    assert_eq!(delta.shift, [512.0, 0.0, 256.0]);
    assert_eq!(fo.rebase_count, 1);

    let r = fo.world_to_local_f32([515.25, 260.125], 10.5);
    assert!((r[0] - 3.25).abs() < 1e-6);
    assert!((r[1] - 10.5).abs() < 1e-6);
    assert!((r[2] - 4.125).abs() < 1e-6);
}

#[test]
fn floating_origin_50km_east_100km_north_sub_millimeter_and_bounded_f32() {
    let mut fo = FloatingOrigin::for_enu([0.0, 0.0], ENU_REBASE_THRESHOLD_M);
    let mut cam_f32 = [0.0_f32, 480.12, 0.0];
    let mut tiles_f32 = [[12.5_f32, 0.0, -8.25], [-40.0, 0.0, 22.75]];
    let tile_world_f64 = [[12.5_f64, 0.0, -8.25], [-40.0, 0.0, 22.75]];
    let mut vehicles_f32 = [[0.0_f32, 480.12, 0.0]];
    let mut actors_f32 = [[2.5_f32, 480.12, -1.5]];
    let instance_world_f64 = [
        [50_000.123_4_f64, 480.12, 100_000.567_8],
        [49_980.25, 481.50, 99_990.75],
    ];
    let ident = [
        [1.0_f32, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut instance_mats = [ident, ident];
    let mut prev_world = [0.0_f64, 480.12, 0.0];
    let mut rebases = 0u64;

    // 50 km east + 100 km north in 250 m legs (447+ steps, > 200 quantized rebases).
    let steps = 500usize;
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let obs = [50_000.0 * t + 0.37, 480.12, 100_000.0 * t - 0.61];
        cam_f32[0] += (obs[0] - prev_world[0]) as f32;
        cam_f32[2] += (obs[2] - prev_world[2]) as f32;
        vehicles_f32[0][0] += (obs[0] - prev_world[0]) as f32;
        vehicles_f32[0][2] += (obs[2] - prev_world[2]) as f32;
        actors_f32[0][0] += (obs[0] - prev_world[0]) as f32;
        actors_f32[0][2] += (obs[2] - prev_world[2]) as f32;
        prev_world = obs;

        let frame = RebaseSceneFrame {
            camera_target_f32: &mut cam_f32,
            terrain_tile_origins_f32: &mut tiles_f32,
            vehicle_origins_f32: &mut vehicles_f32,
            actor_origins_f32: &mut actors_f32,
            instance_world_origins_f64: &instance_world_f64,
            instance_matrices_f32: &mut instance_mats,
        };
        if recenter_quantized_and_apply_scene(&mut fo, obs, frame).is_some() {
            rebases += 1;
        }
        let local_dist = (cam_f32[0] as f64).hypot(cam_f32[2] as f64);
        assert!(
            local_dist <= ENU_REBASE_THRESHOLD_M + 1e-3,
            "step {i}: local f32 dist {local_dist} exceeded 512 m"
        );
        let back = fo.local_to_world_f64(cam_f32);
        assert!((back[0] - obs[0]).abs() < 1e-3, "step {i}: X err {}", (back[0] - obs[0]).abs());
        assert!((back[2] - obs[2]).abs() < 1e-3, "step {i}: Z err {}", (back[2] - obs[2]).abs());
    }

    assert!(rebases >= 100, "expected >100 rebases across 111.8 km, got {rebases}");
    let tile_back = fo.local_to_world_f64(tiles_f32[0]);
    assert!((tile_back[0] - tile_world_f64[0][0]).abs() < 1e-2);
    assert!((tile_back[2] - tile_world_f64[0][2]).abs() < 1e-2);
    let inst_local = [
        instance_mats[0][3][0],
        instance_mats[0][3][1],
        instance_mats[0][3][2],
    ];
    let inst_back = fo.local_to_world_f64(inst_local);
    assert!((inst_back[0] - instance_world_f64[0][0]).abs() < 1e-3);
    assert!((inst_back[1] - instance_world_f64[0][1]).abs() < 1e-3);
    assert!((inst_back[2] - instance_world_f64[0][2]).abs() < 1e-3);
}

#[test]
fn continuous_world_resolves_social_trust_paraconsistent_overlap_exclusions_and_feather_height() {
    let mut reg = SpatialZoneRegistry::default();
    reg.register_zone(SpatialZoneDescriptor {
        zone_uri: "qualia://eco-intent/cotter-valley-base".into(),
        sha256: "aaaa".into(),
        min_xz: [-1000.0, -1000.0],
        max_xz: [2000.0, 2000.0],
        priority_layer: 0,
        trust_principal: SocialTrustPrincipal::SubscribedCommons,
        epoch_valid_from: 0,
        epoch_valid_until: None,
        base_elevation_m: 500.0,
        feather_margin_m: 10.0,
        edge_skirt_m: 2.0,
        exclusions: vec![],
    });
    reg.register_zone(SpatialZoneDescriptor {
        zone_uri: "qualia://community/field-studio-steward".into(),
        sha256: "bbbb".into(),
        min_xz: [1480.0, 440.0],
        max_xz: [1540.0, 500.0],
        priority_layer: 2,
        trust_principal: SocialTrustPrincipal::TrustedCircle,
        epoch_valid_from: 100,
        epoch_valid_until: None,
        base_elevation_m: 504.0,
        feather_margin_m: 10.0,
        edge_skirt_m: 2.0,
        exclusions: vec![ExclusionVolume {
            min_xz: [1500.0, 460.0],
            max_xz: [1515.0, 475.0],
        }],
    });
    reg.register_zone(SpatialZoneDescriptor {
        zone_uri: "qualia://peer/alt-studio-proposal".into(),
        sha256: "cccc".into(),
        min_xz: [1485.0, 445.0],
        max_xz: [1535.0, 495.0],
        priority_layer: 2,
        trust_principal: SocialTrustPrincipal::UntrustedSandbox,
        epoch_valid_from: 200,
        epoch_valid_until: None,
        base_elevation_m: 510.0,
        feather_margin_m: 10.0,
        edge_skirt_m: 2.0,
        exclusions: vec![],
    });

    let view = reg.resolve_view(WorldPos64::new(1505.0, 504.0, 465.0), 100.0, 500);
    assert_eq!(view.mounted_zones.len(), 2);
    assert_eq!(
        view.mounted_zones[1].zone_uri,
        "qualia://community/field-studio-steward"
    );
    assert_eq!(view.paraconsistent_alternatives.len(), 1);
    assert!(reg.is_excluded_for_layer(&view, 0, 1505.0, 465.0));
    assert!(!reg.is_excluded_for_layer(&view, 0, 1490.0, 450.0));
    assert!((reg.sample_ground_height(&view, 1510.0, 470.0) - 504.0).abs() < 1e-6);
    let edge_h = reg.sample_ground_height(&view, 1485.0, 470.0);
    assert!(
        edge_h > 500.5 && edge_h < 503.5,
        "expected smooth feather height, got {edge_h}"
    );
}

#[test]
fn m64_decoder_reads_v2_and_v3_bilinear_hydrology_and_normalizes_corrupt_subterranean_datum() {
    let v2_bytes = build_test_m64_container(2, 16, 16, 531.4, |ix, iz| {
        let elev_mm = 4_000 + (ix as i32) * 200 + (iz as i32) * 100;
        let is_river = (6..=9).contains(&ix);
        let depth_mm = if is_river { 850 } else { 0 };
        let vel = if is_river { [120, 640] } else { [0, 0] };
        let shear = if is_river { 28 } else { 185 };
        (elev_mm, depth_mm, vel, shear)
    });
    let decoded_v2 = decode_m64_height_and_hydrology(&v2_bytes).expect("valid v2 m64");
    assert_eq!(decoded_v2.version, 2);
    assert_eq!(decoded_v2.grid_size, [16, 16]);
    assert!(!decoded_v2.legacy_subterranean_datum_rebased);

    let mut plenum = PlenumWorld::new(WorldPos64::new(0.0, 0.0, 0.0));
    plenum
        .mount_m64_bytes("cotter-near", [0.0, 0.0], [15.0, 15.0], &v2_bytes)
        .expect("mount v2");
    let (elev, depth, flow, shear) = plenum.sample_ground_and_water(7.5, 4.5);
    assert!(
        (elev - 5.95).abs() < 1e-4,
        "expected 5.95 m bilinear elev, got {elev}"
    );
    assert!(depth > 0.75, "expected river depth > 0.75 m, got {depth}");
    assert!(
        flow[1] > 0.50,
        "expected southward flow > 0.5 m/s, got {:?}",
        flow
    );
    assert!((shear - 28.0).abs() < 1.0);

    let corrupt_v3 = build_test_m64_container(3, 64, 64, -300.0, |ix, iz| {
        let t = ((ix + iz) as f64) / 126.0;
        let mm = (-301_500.0 + t * (301_500.0 - 241_700.0)).round() as i32;
        (mm, 0, [0, 0], 0)
    });
    let rebased = decode_m64_height_and_hydrology(&corrupt_v3).expect("v3 rebased cleanly");
    assert_eq!(rebased.version, 3);
    assert_eq!(rebased.header_bytes, 192);
    assert!(rebased.legacy_subterranean_datum_rebased);
    assert!((rebased.applied_datum_rebase_m - 300.0).abs() < 1e-5);
    assert!((rebased.heights_m[0] - (-1.5)).abs() < 1e-3);
    assert!((*rebased.heights_m.last().unwrap() - 58.3).abs() < 1e-2);

    let mut tampered = v2_bytes.clone();
    tampered[140] ^= 0xFF;
    assert!(decode_m64_height_and_hydrology(&tampered).is_err());
}

#[test]
fn four_stratum_bitemporal_clock_rewinds_earthworks_in_1834_and_recovers_2003_fire() {
    let mut plenum = PlenumWorld::new(WorldPos64::new(0.0, 0.0, 0.0));
    let modern_lidar = build_test_m64_container(2, 16, 16, 531.4, |_ix, _iz| {
        (4_500, 420, [0, 500], 950)
    });
    plenum
        .mount_m64_bytes("cotter-main", [-100.0, -50.0], [100.0, 200.0], &modern_lidar)
        .unwrap();

    assert_eq!(
        BitemporalEarthClock::from_legacy_epoch("present", 0).valid_year,
        2026.0
    );
    assert!(BitemporalEarthClock::from_legacy_epoch("nearFuture", 0).valid_year > 2026.0);
    assert!(BitemporalEarthClock::from_legacy_epoch("Pre-2013", 0).valid_year < 2013.0);
    assert_eq!(
        BitemporalEarthClock::from_legacy_epoch("2013-2026", 0).valid_year,
        2026.0
    );
    assert!(BitemporalEarthClock::from_legacy_epoch("2027+", 0).valid_year > 2026.0);
    assert_eq!(
        BitemporalEarthClock::from_legacy_epoch("1834", 0).valid_year,
        1834.0
    );

    plenum.set_epoch_str("2026", 1_798_000_000);
    let s_2026 = plenum.sample_four_strata(-20.0, 148.0);
    assert!((s_2026.earthwork_weight_01 - 1.0).abs() < 1e-6);
    assert!((s_2026.effective_elevation_m - 4.5).abs() < 1e-3);
    assert!(s_2026.effective_shear_kpa > 900.0);

    plenum.set_epoch_str("1834", 1_798_000_000);
    let s_1834 = plenum.sample_four_strata(-20.0, 148.0);
    assert_eq!(s_1834.earthwork_weight_01, 0.0);
    assert_eq!(s_1834.earthwork_cut_fill_delta_m, 0.0);
    assert!((s_1834.effective_elevation_m - (4.5 + 0.68)).abs() < 1e-3);
    assert!((s_1834.effective_shear_kpa - DEFAULT_NATURAL_REGOLITH_SHEAR_KPA).abs() < 1e-3);
    assert!(s_1834.river_discharge_m3s > s_2026.river_discharge_m3s);
    assert_eq!(s_1834.canopy_fire_recovery_01, 1.0);

    plenum.set_epoch_str("1920", 1_798_000_000);
    let pad_1920 = plenum.sample_four_strata(24.0, 18.0);
    assert_eq!(pad_1920.earthwork_weight_01, 0.0);
    plenum.set_epoch_str("1980s", 1_798_000_000);
    let pad_1984 = plenum.sample_four_strata(24.0, 18.0);
    assert!((pad_1984.earthwork_weight_01 - 1.0).abs() < 1e-6);

    plenum.set_epoch_str("2003.1", 1_798_000_000);
    let fire_2003 = plenum.sample_four_strata(0.0, 0.0);
    assert!(fire_2003.canopy_fire_recovery_01 < 0.25);
    assert!(fire_2003.fire_char_intensity_01 > 0.85);
    assert!(s_2026.canopy_fire_recovery_01 > 0.90);
    assert!((0.15..=1.35).contains(&s_2026.species_age_factor));
}

#[test]
fn live_plenum_singleton_fallback_and_mounted_m64_rewind_earthworks() {
    ensure_catchment_m64_streamed();
    reset_live_plenum_for_test();

    set_live_plenum_epoch("2026");
    assert!(sample_live_plenum_ground(-20.0, 148.0).is_none());
    let fb_2026 = sample_live_plenum_with_fallback(-20.0, 148.0, 4.50);
    assert!((fb_2026.effective_elevation_m - 4.50).abs() < 1e-4);

    set_live_plenum_epoch("1834");
    let fb_1834 = sample_live_plenum_with_fallback(-20.0, 148.0, 4.50);
    assert_eq!(fb_1834.earthwork_weight_01, 0.0);
    assert!((fb_1834.effective_elevation_m - 5.18).abs() < 1e-3);
    assert!(sample_live_plenum_ground(-20.0, 148.0).is_some());

    let m64_bytes = build_test_m64_container(2, 16, 16, 531.4, |_ix, _iz| {
        (3_800, 600, [0, 450], 950)
    });
    mount_live_catchment_m64(&m64_bytes).expect("mount live catchment m64");
    assert!(live_plenum_has_mounted_m64());

    set_live_plenum_epoch("present");
    let live_2026 = sample_live_plenum_ground(10.0, 148.0).expect("mounted m64 sample");
    assert!((live_2026.effective_elevation_m - 3.80).abs() < 1e-3);
    assert!(live_2026.fluid_depth_m > 0.50);

    let via_fb = sample_live_plenum_with_fallback(10.0, 148.0, 99.0);
    assert!(
        (via_fb.effective_elevation_m - 3.80).abs() < 1e-3,
        "mounted m64 overrides fallback"
    );
}

#[test]
fn multi_mode_live_rebase_shifts_camera_goal_vehicle_trailer_walker_placements_and_dem_atomically() {
    use crate::runtime::locomotion::{clear_dem_heightfield, register_dem_heightfield_f32, sample_active_dem_height};
    let plane_h = |wx: f64, wz: f64| 12.0 + 0.02 * wx + 0.015 * wz;
    let (n, lo, hi) = (33usize, -200.0_f64, 2200.0_f64);
    let grid: Vec<f32> = (0..n * n)
        .map(|k| plane_h(lo + (hi - lo) * ((k % n) as f64 / (n - 1) as f64), lo + (hi - lo) * ((k / n) as f64 / (n - 1) as f64)) as f32)
        .collect();
    register_dem_heightfield_f32(lo, hi, lo, hi, n, n, grid).expect("mount DEM");
    let mut fo = FloatingOrigin::for_enu([0.0, 0.0], ENU_REBASE_THRESHOLD_M);
    let (mut cam, mut goal) = ([0.0_f32, 14.0, 0.0], [1.25_f32, 14.0, -0.75]);
    let (mut veh, mut trailer, mut walker) = ([10.0_f64, 5.0], [5.5_f64, 5.0], [12.0_f64, 12.2, 6.0]);
    let mut placements = [[100.25_f64, 15.0, 80.5], [1400.75, 42.0, 1200.25]];
    let (mut w_cam, mut w_goal, mut w_veh, mut w_tr, mut w_walk, w_places) = ([0.0, 14.0, 0.0], [1.25, 14.0, -0.75], veh, trailer, walker, placements);
    let mut mode_rebases = [0u32; 3]; // [Drive, WalkExplore, FlyGlide]
    for (m, (sdx, sdz)) in [(180.0, 90.0), (160.0, 110.0), (190.0, 120.0)].into_iter().enumerate() {
        if m == 1 { walker[0] = veh[0]; walker[2] = veh[1]; w_walk[0] = w_veh[0]; w_walk[2] = w_veh[1]; }
        for _ in 0..4 {
            cam[0] += sdx as f32; cam[2] += sdz as f32; goal[0] += sdx as f32; goal[2] += sdz as f32;
            w_cam[0] += sdx; w_cam[2] += sdz; w_goal[0] += sdx; w_goal[2] += sdz;
            if m == 0 {
                veh[0] += sdx; veh[1] += sdz; w_veh[0] += sdx; w_veh[1] += sdz;
                trailer[0] += sdx; trailer[1] += sdz; w_tr[0] += sdx; w_tr[1] += sdz;
            } else {
                walker[0] += sdx; walker[2] += sdz; w_walk[0] += sdx; w_walk[2] += sdz;
            }
            let obs = match m { 0 => [veh[0], 14.0, veh[1]], 1 => walker, _ => [cam[0] as f64, cam[1] as f64, cam[2] as f64] };
            if RebaseSceneFrame::recenter_quantized_live_world(&mut fo, obs, &mut cam, &mut goal, &mut veh, Some(&mut trailer), &mut walker, |dx, dz| {
                for p in &mut placements { p[0] -= dx; p[2] -= dz; }
            }).is_some() {
                mode_rebases[m] += 1;
            }
            let [ax, az] = fo.anchor_enu;
            assert!((ax + cam[0] as f64 - w_cam[0]).abs() < 1e-3 && (az + cam[2] as f64 - w_cam[2]).abs() < 1e-3);
            assert!((ax + goal[0] as f64 - w_goal[0]).abs() < 1e-3 && (az + goal[2] as f64 - w_goal[2]).abs() < 1e-3);
            assert!((ax + veh[0] - w_veh[0]).abs() < 1e-3 && (az + veh[1] - w_veh[1]).abs() < 1e-3);
            assert!((ax + trailer[0] - w_tr[0]).abs() < 1e-3 && (az + trailer[1] - w_tr[1]).abs() < 1e-3);
            assert!((ax + walker[0] - w_walk[0]).abs() < 1e-3 && (az + walker[2] - w_walk[2]).abs() < 1e-3);
            for (p, wp) in placements.iter().zip(w_places.iter()) {
                assert!((ax + p[0] - wp[0]).abs() < 1e-3 && (az + p[2] - wp[2]).abs() < 1e-3);
            }
            assert!((sample_active_dem_height(veh[0], veh[1]).expect("veh DEM") - plane_h(w_veh[0], w_veh[1])).abs() < 1e-3);
            assert!((sample_active_dem_height(walker[0], walker[2]).expect("walk DEM") - plane_h(w_walk[0], w_walk[2])).abs() < 1e-3);
        }
    }
    clear_dem_heightfield();
    assert!(mode_rebases.iter().all(|&c| c >= 1), "expected >=1 rebase per mode: {mode_rebases:?}");
}
