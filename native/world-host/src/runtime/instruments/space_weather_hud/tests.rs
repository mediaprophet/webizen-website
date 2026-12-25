//! Unit tests for `space_weather_hud`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::runtime::knowledge::QuinIndex;
use std::collections::BTreeMap;

fn sample_q42_index() -> QuinIndex {
    let mut index: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let mut add = |s: &str, p: &str, o: &str| {
        index
            .entry((format!("<{s}>"), format!("<{SWX_NS}{p}>")))
            .or_default()
            .push(o.to_string());
    };
    add(ROOT_URI, "solarCycle", "\"25\"^^<http://www.w3.org/2001/XMLSchema#integer>");
    add(ROOT_URI, "sunspotNumber", "\"94.48419952392578\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(ROOT_URI, "f107RadioFluxSfu", "\"143.58737182617188\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE2_URI, "solarWindSpeedKmS", "\"680.0\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE2_URI, "protonDensityCm3", "\"14.0\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE2_URI, "dynamicPressureNpa", "\"10.8318\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE2_URI, "imfBzGSM", "\"-14.8\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE2_URI, "magnetopauseStandoffRe", "\"6.3738\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE2_URI, "bowShockRe", "\"9.6634\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE2_URI, "dstIndexNt", "\"-298.4\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE2_URI, "kpIndex", "\"9.0\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE2_URI, "noaaGScale", "\"5\"^^<http://www.w3.org/2001/XMLSchema#integer>");
    add(STAGE3_URI, "birkelandCurrentMomentAm", "\"1400000.0\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE3_URI, "tecTecu", "\"38.49\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE3_URI, "auroralOvalEquatorwardLatDeg", "\"47.6\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE4_URI, "gaecEzGroundVm", "\"-130.0\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE4_URI, "gaecJzPaM2", "\"2.4\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE4_URI, "forbushDecreasePct", "\"4.8\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE5_URI, "regionalKIndex", "\"6\"^^<http://www.w3.org/2001/XMLSchema#integer>");
    add(STAGE5_URI, "groundDbDtNtS", "\"42.5\"^^<http://www.w3.org/2001/XMLSchema#double>");
    add(STAGE5_URI, "telluricGeoelectricFieldVm", "\"1.85\"^^<http://www.w3.org/2001/XMLSchema#double>");
    QuinIndex { index, rows: 21 }
}

#[test]
fn hydrates_cycle25_storm_from_quin_index_and_toggles_modes() {
    let idx = sample_q42_index();
    let snap = SpaceWeatherSnapshot::from_quin_index(&idx);
    assert!(snap.hydrated_from_q42);
    assert_eq!(snap.solar_cycle, 25);
    assert!((snap.solar_wind_km_s - 680.0).abs() < 1e-6);
    assert!((snap.imf_bz_nt - (-14.8)).abs() < 1e-6);
    assert!((snap.kp_index - 9.0).abs() < 1e-6);
    assert_eq!(snap.noaa_g_scale, 5);
    assert!((snap.magnetopause_re - 6.3738).abs() < 1e-6);
    assert!((snap.dst_nt - (-298.4)).abs() < 1e-6);
    assert!((snap.f107_sfu - 143.587_371_826_171_88).abs() < 1e-6);
    assert_eq!(snap.regional_k_index, 6);
    assert!((snap.telluric_e_vm - 1.85).abs() < 1e-6);
    assert!(snap.aurora_australis_active());
    assert!(snap.canberra_aurora_badge().contains("Aurora Australis ACTIVE"));

    let quiet = snap.for_mode(SpaceWeatherMode::QuietSolarWind);
    assert_eq!(quiet.mode, SpaceWeatherMode::QuietSolarWind);
    assert!(!quiet.aurora_australis_active());
    assert!((quiet.kp_index - 2.3).abs() < 1e-6);
    assert!((quiet.imf_bz_nt - 2.1).abs() < 1e-6);
    assert!((quiet.solar_wind_km_s - 385.0).abs() < 1e-6);
    assert!(quiet.mode_summary().contains("Quiet Kp 2.3"));

    let storm = quiet.for_mode(SpaceWeatherMode::Cycle25BenchmarkStorm);
    assert!(storm.aurora_australis_active());
    assert!(storm.mode_summary().contains("G5 Storm Kp 9.0"));
}

#[test]
fn verify_emf_header_accepts_q42emf64_v4_prefix_and_rejects_corrupt() {
    let mut hdr = [0u8; 64];
    hdr[0..8].copy_from_slice(EMF_MAGIC);
    hdr[8..10].copy_from_slice(&4u16.to_le_bytes());
    hdr[10..12].copy_from_slice(&128u16.to_le_bytes());
    hdr[12..16].copy_from_slice(&0u32.to_le_bytes());
    hdr[16..24].copy_from_slice(&4_205_952u64.to_le_bytes());
    hdr[24..32].copy_from_slice(&128u64.to_le_bytes());
    hdr[32..36].copy_from_slice(&64u32.to_le_bytes());
    hdr[36..38].copy_from_slice(&128u16.to_le_bytes());
    hdr[38..40].copy_from_slice(&1u16.to_le_bytes());
    hdr[40..48].copy_from_slice(&8320u64.to_le_bytes());
    hdr[48..56].copy_from_slice(&3312u64.to_le_bytes());

    let parsed = verify_emf_header(&hdr).expect("valid Q42EMF64 v4 header");
    assert_eq!(parsed.version, 4);
    assert_eq!(parsed.header_bytes, 128);
    assert_eq!(parsed.file_bytes, 4_205_952);
    assert_eq!(parsed.brick_count, 64);
    assert_eq!(parsed.metadata_offset, 8320);
    assert_eq!(parsed.metadata_len, 3312);

    let mut bad_magic = hdr;
    bad_magic[0] = b'X';
    assert!(verify_emf_header(&bad_magic).is_none());
    assert!(verify_emf_header(&hdr[..32]).is_none());
}

#[test]
fn policy_no_banned_tokens_in_space_weather_copy() {
    let snap = SpaceWeatherSnapshot::cycle25_benchmark_default();
    let quiet = snap.for_mode(SpaceWeatherMode::QuietSolarWind);
    let banned_vocab = [
        concat!("tes", "la"),
        concat!("space", "x"),
        concat!("el", "on"),
        concat!("sover", "eign"),
    ];
    for text in [
        VOLUME_URL,
        EMF_URL,
        snap.l1_summary().as_str(),
        snap.geomag_summary().as_str(),
        snap.mode_summary().as_str(),
        quiet.mode_summary().as_str(),
    ] {
        let low = text.to_ascii_lowercase();
        for needle in banned_vocab {
            assert!(!low.contains(needle), "banned token {needle} in {text}");
        }
    }
}
