//! Unit tests for QBDL probing, selective range planning, and LRU package caching.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::runtime::stream::selection::AdmittedAssetReceipt;
use qualia_core_db::bundle::{BundleWriter, BUNDLE_HEADER_SIZE};

fn build_sample_species_hmc() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut w = BundleWriter::new();
    let q42_bytes = b"Q42V\x04\x00\x00\x00taxon-graph".to_vec();
    let vibe_bytes = b"module acacia; pure fn sway() -> f64 { return 0.65; }".to_vec();
    let compact_10d = b"10d\0compact-mesh-payload".to_vec();
    let pbr_10d = vec![0xAB; 256];
    let huge_emf_header = b"Q42EMF64-huge-field-header".to_vec();
    let mut huge_emf = huge_emf_header.clone();
    huge_emf.resize(MAX_FULL_EMF_ENTRY_BYTES + 1024, 0x3C);

    w.add_file("inputs/taxon.q42", "q42", q42_bytes, None).unwrap();
    w.add_file("logic/actuation.vibe", "vibe", vibe_bytes, None).unwrap();
    w.add_file("outputs/acacia-pycnantha-pbr.10d", "10d", pbr_10d, None)
        .unwrap();
    w.add_file("outputs/acacia-pycnantha.10d", "10d", compact_10d, None)
        .unwrap();
    w.add_file("outputs/acacia-pycnantha-field.emf", "emf", huge_emf, None)
        .unwrap();
    (w.build().unwrap(), q42_bytes_ref(), huge_emf_header)
}

fn q42_bytes_ref() -> Vec<u8> {
    b"Q42V\x04\x00\x00\x00taxon-graph".to_vec()
}

#[test]
fn qbdl_header_and_index_range_probe_decodes_and_verifies_sha256() {
    let (bundle, q42_expected, _) = build_sample_species_hmc();
    let header_slice = &bundle[..BUNDLE_HEADER_SIZE];
    let probe = parse_hmc_header_bytes(header_slice).expect("valid 64B header");
    assert_eq!(probe.version, 1);
    assert_eq!(probe.entry_count, 5);
    assert_eq!(probe.total_length, bundle.len() as u64);

    let idx_start = probe.index_offset as usize;
    let idx_end = idx_start + probe.index_length as usize;
    let (decoded_probe, entries) =
        decode_hmc_directory(header_slice, &bundle[idx_start..idx_end]).expect("index decode");
    assert_eq!(decoded_probe, probe);
    assert_eq!(entries.len(), 5);

    let q42_entry = entries
        .iter()
        .find(|e| e.key == "inputs/taxon.q42")
        .expect("taxon.q42");
    let q42_slice =
        &bundle[q42_entry.offset as usize..(q42_entry.offset + q42_entry.length) as usize];
    assert_eq!(q42_slice, q42_expected.as_slice());
    assert!(verify_ranged_entry_sha256(q42_entry, q42_slice).is_ok());

    let mut tampered = q42_slice.to_vec();
    tampered[0] ^= 0xFF;
    assert!(verify_ranged_entry_sha256(q42_entry, &tampered).is_err());
}

#[test]
fn selective_plan_fetches_single_lod_skips_unused_emf_m64_qac_and_honors_explicit_queries() {
    let mut w = BundleWriter::new();
    w.add_file("inputs/taxon.q42", "q42", q42_bytes_ref(), None).unwrap();
    w.add_file(
        "logic/actuation.vibe",
        "vibe",
        b"module acacia; pure fn sway() -> f64 { return 0.65; }".to_vec(),
        None,
    )
    .unwrap();
    w.add_file("outputs/acacia-pycnantha-pbr.10d", "10d", vec![0xAB; 512], None)
        .unwrap();
    w.add_file(
        "outputs/acacia-pycnantha.10d",
        "10d",
        b"10d\0compact-primary".to_vec(),
        None,
    )
    .unwrap();
    w.add_file("outputs/lods/lod0.10d", "10d", b"10d\0lod0".to_vec(), None)
        .unwrap();
    w.add_file(
        "outputs/lods/aboveground-lod1.10d",
        "10d",
        b"10d\0lod1".to_vec(),
        None,
    )
    .unwrap();
    w.add_file("outputs/lods/lod2.10d", "10d", b"10d\0lod2".to_vec(), None)
        .unwrap();
    w.add_file("outputs/holo.10d", "10d", b"10d\0holo".to_vec(), None)
        .unwrap();
    w.add_file(
        "textures/ktx2/foliage/bc.ktx2",
        "ktx2",
        vec![0xCC; 4096],
        Some(
            br#"{"base_width":2048,"base_height":2048,"mip_prefix_lengths":[4096,1024,256,64]}"#
                .to_vec(),
        ),
    )
    .unwrap();
    w.add_file(
        "fields/water-optics.emf",
        "emf",
        vec![0x3C; 2_102_424],
        Some(
            br#"{"inline_envelope":{"epsilon_relative":80.1,"conductivity_s_per_m":0.019}}"#
                .to_vec(),
        ),
    )
    .unwrap();
    let mut huge_emf = b"Q42EMF64-huge-field-header".to_vec();
    huge_emf.resize(MAX_FULL_EMF_ENTRY_BYTES + 1024, 0x3C);
    w.add_file("outputs/acacia-pycnantha-field.emf", "emf", huge_emf, None)
        .unwrap();
    w.add_file("substrate/soil.m64", "m64", vec![0x64; 1024], None)
        .unwrap();
    w.add_file("audio/rustle.qac", "qac", vec![0x51; 1024], None)
        .unwrap();

    let bundle = w.build().unwrap();
    let probe = parse_hmc_header_bytes(&bundle[..BUNDLE_HEADER_SIZE]).unwrap();
    let idx_slice =
        &bundle[probe.index_offset as usize..(probe.index_offset + probe.index_length) as usize];
    let (_, entries) = decode_hmc_directory(&bundle[..BUNDLE_HEADER_SIZE], idx_slice).unwrap();

    let plan = plan_selective_hmc_fetches(&entries);
    let geom_items: Vec<&SelectiveFetchItem> = plan
        .items
        .iter()
        .filter(|i| {
            matches!(
                i.fetch_kind,
                SelectiveFetchKind::Primary10d
                    | SelectiveFetchKind::Lod10d(_)
                    | SelectiveFetchKind::Holo10d
                    | SelectiveFetchKind::Impostor
            )
        })
        .collect();
    assert_eq!(geom_items.len(), 1, "must fetch ONLY ONE .10d geometry entry");
    assert_eq!(geom_items[0].entry.key, "outputs/acacia-pycnantha.10d");
    assert!(
        !plan.items.iter().any(|i| matches!(
            i.fetch_kind,
            SelectiveFetchKind::EmfFull
                | SelectiveFetchKind::EmfHeaderPrefix
                | SelectiveFetchKind::M64
                | SelectiveFetchKind::Qac
        )),
        "initial web mount must skip .emf, .m64, and .qac slices"
    );
    assert!(plan.inline_optical_envelope.from_toc_meta);
    assert!((plan.inline_optical_envelope.epsilon_relative - 80.1).abs() < 1e-6);
    assert!((plan.inline_optical_envelope.conductivity_s_per_m - 0.019).abs() < 1e-6);

    let mid_policy = HmcFetchPolicy::for_runtime_view("tier-b", 55.0, None);
    let mid_plan = plan_selective_hmc_fetches_with_policy(&entries, &mid_policy);
    let mid_geom: Vec<&SelectiveFetchItem> = mid_plan
        .items
        .iter()
        .filter(|i| {
            matches!(
                i.fetch_kind,
                SelectiveFetchKind::Primary10d | SelectiveFetchKind::Lod10d(_)
            )
        })
        .collect();
    assert_eq!(mid_geom.len(), 1);
    assert_eq!(mid_geom[0].entry.key, "outputs/lods/aboveground-lod1.10d");
    let ktx_item = mid_plan
        .items
        .iter()
        .find(|i| matches!(i.fetch_kind, SelectiveFetchKind::TextureKtx2Prefix { .. }))
        .expect("ktx2 mip prefix planned");
    assert_eq!(ktx_item.end_inclusive - ktx_item.start + 1, 256);

    let far_policy = HmcFetchPolicy::for_runtime_view("tier-c", 40.0, None);
    let far_plan = plan_selective_hmc_fetches_with_policy(&entries, &far_policy);
    let far_geom: Vec<&SelectiveFetchItem> = far_plan
        .items
        .iter()
        .filter(|i| {
            matches!(
                i.fetch_kind,
                SelectiveFetchKind::Primary10d | SelectiveFetchKind::Lod10d(_)
            )
        })
        .collect();
    assert_eq!(far_geom.len(), 1);
    assert_eq!(far_geom[0].entry.key, "outputs/lods/lod2.10d");

    let instrument_policy = HmcFetchPolicy {
        include_emf: true,
        include_m64: true,
        include_qac: true,
        ..HmcFetchPolicy::default()
    };
    let inst_plan = plan_selective_hmc_fetches_with_policy(&entries, &instrument_policy);
    let huge_emf_item = inst_plan
        .items
        .iter()
        .find(|i| i.entry.key == "outputs/acacia-pycnantha-field.emf")
        .expect("huge emf header planned when explicitly requested");
    assert_eq!(huge_emf_item.fetch_kind, SelectiveFetchKind::EmfHeaderPrefix);
    assert_eq!(
        huge_emf_item.end_inclusive - huge_emf_item.start + 1,
        EMF_HEADER_PREFIX_BYTES
    );
    assert!(inst_plan.items.iter().any(|i| i.fetch_kind == SelectiveFetchKind::M64));
    assert!(inst_plan.items.iter().any(|i| i.fetch_kind == SelectiveFetchKind::Qac));

    let mut pbr_only = BundleWriter::new();
    pbr_only
        .add_file("outputs/only-pbr.10d", "10d", b"10d\0pbr".to_vec(), None)
        .unwrap();
    let pbr_bundle = pbr_only.build().unwrap();
    let p = parse_hmc_header_bytes(&pbr_bundle[..BUNDLE_HEADER_SIZE]).unwrap();
    let (_, pbr_entries) = decode_hmc_directory(
        &pbr_bundle[..BUNDLE_HEADER_SIZE],
        &pbr_bundle[p.index_offset as usize..(p.index_offset + p.index_length) as usize],
    )
    .unwrap();
    let fallback_plan = plan_selective_hmc_fetches(&pbr_entries);
    assert!(!fallback_plan.inline_optical_envelope.from_toc_meta);
    assert!((fallback_plan.inline_optical_envelope.epsilon_relative - 78.4).abs() < 1e-6);
    assert!((fallback_plan.inline_optical_envelope.conductivity_s_per_m - 0.012).abs() < 1e-6);
    assert_eq!(
        select_primary_10d_entry(&pbr_entries).map(|e| e.key.as_str()),
        Some("outputs/only-pbr.10d")
    );

    assert!(should_abort_oversized_http200_fallback(200, Some(8 * 1024 * 1024), 64));
    assert!(!should_abort_oversized_http200_fallback(206, Some(8 * 1024 * 1024), 64));
    assert!(!should_abort_oversized_http200_fallback(200, Some(512 * 1024), 64));
    assert!(!should_abort_oversized_http200_fallback(200, Some(3 * 1024 * 1024), 2 * 1024 * 1024));
}

#[test]
fn hmc_package_cache_roundtrips_releases_raw_buffers_to_receipt_and_evicts() {
    clear_hmc_package_cache();
    let url = "/poiesis/community-powered-site-bay/dist/community-powered-site-bay.hmc";
    let pkg = LoadedHmcPackage {
        id: "powered-site-bay".into(),
        url: url.into(),
        total_bundle_bytes: 65_536,
        transferred_bytes: 12_288,
        q42_volumes: vec![("ontology/artefact.q42".into(), b"Q42V".to_vec())],
        vibe_scripts: vec![("logic/actuation.vibe".into(), "fn tick() -> i64 { 1 }".into())],
        primary_10d: Some(("outputs/powered-site-bay.10d".into(), vec![0x10; 8192])),
        ..Default::default()
    };
    cache_hmc_package(pkg.clone());
    assert_eq!(cached_hmc_package(url), Some(pkg));

    let sha = "c".repeat(64);
    release_hmc_package_raw_buffers(
        url,
        Some("outputs/powered-site-bay.10d".into()),
        AdmittedAssetReceipt::uploaded(sha.clone(), 8192),
    );
    let slim = cached_hmc_package(url).expect("cached slim metadata");
    assert!(slim.primary_10d.is_none());
    assert!(slim.q42_volumes.is_empty());
    assert_eq!(
        slim.admitted_receipt,
        Some(AdmittedAssetReceipt {
            sha256: sha,
            byte_len: 8192,
            uploaded: true,
        })
    );

    clear_hmc_package_cache();
    assert!(cached_hmc_package(url).is_none());
}
