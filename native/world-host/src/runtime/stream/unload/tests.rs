//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Unit tests for `stream::unload`.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

const MIB: u64 = 1024 * 1024;

#[test]
fn omit_and_rebuild_is_not_pr10_unload_scene_parts() {
    assert_eq!(V1_UNLOAD, "omit-and-rebuild");
    let src = concat!(include_str!("mod.rs"), include_str!("eviction.rs"));
    assert!(src.contains("load_scene_assets"));
    assert!(src.contains("not"));
    assert!(src.contains("unload_scene_parts"));
    assert!(!src.contains(&format!("fn bytes_{}", "range")));
    assert!(src.contains("FetchRangeService"));
}

#[test]
fn omitted_ids_are_those_absent_from_the_next_window() {
    let resident = vec![
        "vintage-windup-camper--chassis".into(),
        "habitat-terrain".into(),
    ];
    let next = vec!["habitat-terrain".into(), "tidal-vessel--bronze".into()];
    let omitted = omitted_ids(&resident, &next);
    assert!(omitted.contains(&"vintage-windup-camper--chassis".into()));
    assert!(!omitted.contains(&"habitat-terrain".into()));
    let missing = missing_ids(&resident, &next);
    assert!(missing.contains(&"tidal-vessel--bronze".into()));
    assert!(!missing.contains(&"habitat-terrain".into()));
}

#[test]
fn static_member_url_allows_packages_poiesis_place_volumes_and_intenteco() {
    assert!(static_member_url(
        "/packages/by-sha256/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
    ));
    assert!(static_member_url(
        "/poiesis/station-wagon-field-car/dist/station-wagon-field-car-pbr.10d"
    ));
    assert!(static_member_url("/data/ewm/places/river.q42"));
    assert!(static_member_url("/data/ewm/realms/field-studio-camp.q42"));
    assert!(static_member_url(
        "/intenteco/eucalyptus-blakelyi/aboveground_lod1.10d"
    ));
    assert!(!static_member_url("/data/ewm/first-paint.json"));
    assert!(!static_member_url("https://example.invalid/river.q42"));
    assert!(!static_member_url("/data/ewm/places/../catalog.q42"));
    assert!(!static_member_url("/intenteco/../secrets.10d"));
    assert!(!static_member_url("//data/ewm/places/river.q42"));
}

#[test]
fn tier_budgets_match_tier_a_b_c_specs() {
    let a = TierBudget::for_tier("TierA");
    let b = TierBudget::for_tier("tier-b");
    let c = TierBudget::for_tier("TierC");
    assert_eq!(a.max_bytes, 384 * MIB);
    assert_eq!(a.max_triangles, 650_000);
    assert_eq!(b.max_bytes, 192 * MIB);
    assert_eq!(b.max_triangles, 320_000);
    assert_eq!(c.max_bytes, 96 * MIB);
    assert_eq!(c.max_triangles, 150_000);
}

#[test]
fn lru_eviction_under_tier_c_bytes_and_triangles_respects_pinned_assets() {
    let mut ledger = GpuResidencyLedger::new(TierBudget::tier_c());
    ledger.upsert(ResidentAsset {
        id: "habitat-terrain".into(),
        lod_level: LodLevel::Lod1,
        bytes: 20 * MIB,
        triangles: 30_000,
        last_used_frame: 1,
        pinned: true,
    });
    ledger.upsert(ResidentAsset {
        id: "old-flora-a".into(),
        lod_level: LodLevel::Lod1,
        bytes: 35 * MIB,
        triangles: 50_000,
        last_used_frame: 2,
        pinned: false,
    });
    ledger.upsert(ResidentAsset {
        id: "old-flora-b".into(),
        lod_level: LodLevel::Lod1,
        bytes: 30 * MIB,
        triangles: 45_000,
        last_used_frame: 6,
        pinned: false,
    });

    let desired = vec![
        DesiredAsset {
            id: "habitat-terrain".into(),
            lod_level: LodLevel::Lod1,
            bytes: 20 * MIB,
            triangles: 30_000,
            pinned: true,
        },
        DesiredAsset {
            id: "new-flora-c".into(),
            lod_level: LodLevel::Lod1,
            bytes: 35 * MIB,
            triangles: 55_000,
            pinned: false,
        },
    ];

    let delta = compute_incremental_delta(&ledger, &desired, 10);
    assert_eq!(delta.to_add.len(), 1);
    assert_eq!(delta.to_add[0].id, "new-flora-c");
    assert_eq!(delta.to_drop, vec!["old-flora-a".to_string()]);
    assert_eq!(delta.projected_bytes, 85 * MIB);
    assert_eq!(delta.projected_triangles, 130_000);
    assert!(delta.projected_bytes <= TierBudget::tier_c().max_bytes);
    assert!(delta.projected_triangles <= TierBudget::tier_c().max_triangles);

    ledger.apply_delta(&delta, 10);
    assert!(ledger.get("habitat-terrain").is_some());
    assert!(ledger.get("old-flora-a").is_none());
    assert!(ledger.get("old-flora-b").is_some());
    assert!(ledger.get("new-flora-c").is_some());
    assert_eq!(ledger.total_bytes(), 85 * MIB);
    assert_eq!(ledger.total_triangles(), 130_000);
}

#[test]
fn incremental_delta_tracks_lod_upgrades_and_downgrades() {
    let mut ledger = GpuResidencyLedger::new(TierBudget::tier_a());
    ledger.upsert(ResidentAsset {
        id: "eucalyptus-blakelyi".into(),
        lod_level: LodLevel::Lod2,
        bytes: 4 * MIB,
        triangles: 4_000,
        last_used_frame: 3,
        pinned: false,
    });
    ledger.upsert(ResidentAsset {
        id: "acacia-dealbata".into(),
        lod_level: LodLevel::Lod0,
        bytes: 18 * MIB,
        triangles: 36_000,
        last_used_frame: 3,
        pinned: false,
    });

    let desired = vec![
        DesiredAsset {
            id: "eucalyptus-blakelyi".into(),
            lod_level: LodLevel::Lod0,
            bytes: 20 * MIB,
            triangles: 42_000,
            pinned: false,
        },
        DesiredAsset {
            id: "acacia-dealbata".into(),
            lod_level: LodLevel::Lod1,
            bytes: 8 * MIB,
            triangles: 14_000,
            pinned: false,
        },
    ];

    let delta = compute_incremental_delta(&ledger, &desired, 4);
    assert!(delta.to_add.is_empty());
    assert!(delta.to_drop.is_empty());
    assert_eq!(delta.to_upgrade_lod.len(), 1);
    assert_eq!(delta.to_upgrade_lod[0].id, "eucalyptus-blakelyi");
    assert_eq!(delta.to_upgrade_lod[0].from_lod, LodLevel::Lod2);
    assert_eq!(delta.to_upgrade_lod[0].to_lod, LodLevel::Lod0);
    assert_eq!(delta.to_downgrade_lod.len(), 1);
    assert_eq!(delta.to_downgrade_lod[0].id, "acacia-dealbata");
    assert_eq!(delta.to_downgrade_lod[0].from_lod, LodLevel::Lod0);
    assert_eq!(delta.to_downgrade_lod[0].to_lod, LodLevel::Lod1);
    assert_eq!(delta.projected_bytes, 28 * MIB);
    assert_eq!(delta.projected_triangles, 56_000);
}

#[test]
fn tier_c_triangle_pressure_alone_triggers_lru_eviction() {
    let mut ledger = GpuResidencyLedger::new(TierBudget::tier_c());
    ledger.upsert(ResidentAsset {
        id: "water-base".into(),
        lod_level: LodLevel::Lod1,
        bytes: 2 * MIB,
        triangles: 20_000,
        last_used_frame: 1,
        pinned: true,
    });
    ledger.upsert(ResidentAsset {
        id: "dense-shrub-old".into(),
        lod_level: LodLevel::Lod1,
        bytes: 5 * MIB,
        triangles: 90_000,
        last_used_frame: 2,
        pinned: false,
    });

    let desired = vec![
        DesiredAsset {
            id: "water-base".into(),
            lod_level: LodLevel::Lod1,
            bytes: 2 * MIB,
            triangles: 20_000,
            pinned: true,
        },
        DesiredAsset {
            id: "dense-tree-new".into(),
            lod_level: LodLevel::Lod1,
            bytes: 6 * MIB,
            triangles: 80_000,
            pinned: false,
        },
    ];

    let delta = compute_incremental_delta(&ledger, &desired, 8);
    assert_eq!(delta.to_drop, vec!["dense-shrub-old".to_string()]);
    assert_eq!(delta.projected_triangles, 100_000);
    assert!(delta.projected_triangles <= TierBudget::tier_c().max_triangles);
    assert!(!delta.is_empty());
    ledger.apply_delta(&delta, 8);
    let stats = ledger.stats();
    assert_eq!(stats.tier_id, "tier-c");
    assert_eq!(stats.resident_count, 2);
    assert_eq!(stats.total_triangles, 100_000);
    assert_eq!(ledger.lod_map().get("dense-tree-new"), Some(&LodLevel::Lod1));
    let noop = compute_incremental_delta(&ledger, &desired, 9);
    assert!(noop.is_empty());
}

#[test]
fn unreferenced_evicted_textures_preserves_shared_atlases_until_last_owner_departs() {
    let shared_foliage = "313f959cb7a39ff93051902a3af761845a71de2d0f6a178f701078896f02185a";
    let far_bark = "71a38dd5c128b4f39051902a3af761845a71de2d0f6a178f701078896f029999";
    let mut textures_by_asset: BTreeMap<String, Vec<String>> = BTreeMap::new();
    textures_by_asset.insert("near-gum".into(), vec![shared_foliage.into()]);
    textures_by_asset.insert("far-gum".into(), vec![shared_foliage.into(), far_bark.into()]);

    let retained_step1: BTreeSet<String> = ["near-gum".to_string()].into_iter().collect();
    let evicted_step1 = unreferenced_evicted_textures(
        &["far-gum".to_string()],
        &retained_step1,
        &textures_by_asset,
    );
    assert_eq!(evicted_step1, vec![far_bark.to_string()]);

    textures_by_asset.remove("far-gum");
    let retained_step2: BTreeSet<String> = BTreeSet::new();
    let evicted_step2 = unreferenced_evicted_textures(
        &["near-gum".to_string()],
        &retained_step2,
        &textures_by_asset,
    );
    assert_eq!(evicted_step2, vec![shared_foliage.to_string()]);

    let receipt = AdmittedAssetReceipt::uploaded(shared_foliage, 184_320);
    assert!(receipt.uploaded);
    assert_eq!(receipt.byte_len, 184_320);
}
