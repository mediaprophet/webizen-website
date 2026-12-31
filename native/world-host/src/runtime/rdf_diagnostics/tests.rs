//! Unit tests for `DiagnosticTimeline` scene integrity violations and N3 export.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;

#[test]
fn detects_all_five_current_scene_defects_automatically() {
    let mut tl = DiagnosticTimeline::default();
    tl.update_attention(100.0, [-20.0, 4.0, 28.0], "LocalEnu", "community-grounds", 0);
    // 1. Legacy cauliflower tree admitted at first-paint then evicted at 1.5s
    tl.record_admitted(
        200.0,
        "first-paint",
        "prototype-eucalyptus-lush-near",
        "/intenteco/cotter-woodland-foliage-assemblage/dist/variants/blob.10d",
        "mesh.wgsl",
        12,
        None,
        None,
    );
    tl.record_evicted(
        1500.0,
        "catchment-swap",
        "prototype-eucalyptus-lush-near",
        "is_legacy_replaced_by_catchment",
    );
    // 2. Dual water plane + terrain occlusion
    tl.record_water(
        300.0,
        "/intenteco/cotter-bend-river/dist/variants/lush-woodland-water.hmc",
        "hmc",
        "river",
        "eucalyptus_blackwater",
        0.94,
        8,
        14,
    );
    tl.record_admitted(
        1600.0,
        "catchment-swap",
        "catchment-600m-water",
        "/intenteco/cotter-bend-river/dist/variants/catchment-600m-water.10d",
        "mesh.wgsl",
        1,
        None,
        Some(0.24),
    );
    // 3. Out-of-proportion Jayco camper (2.78m tall, 6.33m long)
    tl.record_admitted(
        400.0,
        "first-paint",
        "vintage-windup-camper-1980s",
        "/poiesis/vintage-windup-camper-1980s/dist/variants/vintage-windup-camper-1980s-36903009079c.10d",
        "mesh.wgsl",
        1,
        Some([2.478, 2.775, 6.326]),
        Some(0.0),
    );
    // 4. Legacy package asset
    tl.record_admitted(
        450.0,
        "first-paint",
        "canberra-reference-terrain",
        "/packages/by-sha256/bb895e81beaa7fc65804b6294e44d7fc334c1277baec8bbd025db287b7e665de",
        "mesh.wgsl",
        1,
        None,
        None,
    );

    let violations = tl.evaluate_violations(5000.0);
    let codes: Vec<&str> = violations.iter().map(|v| v.code).collect();
    assert!(codes.contains(&"LegacyAssetMounted"));
    assert!(codes.contains(&"PostBootAssetWipeout"));
    assert!(codes.contains(&"DualWaterPlaneCollision"));
    assert!(codes.contains(&"RiverTerrainOcclusion"));
    assert!(codes.contains(&"MetricEnvelopeViolation"));
    assert!(codes.contains(&"SparseWoodlandFlora"));
    assert!(codes.contains(&"PhantomPlaceMenu"));

    let n3 = tl.to_n3(5000.0);
    assert!(n3.contains("@prefix diag: <https://webizen.au/ontology/diagnostics#> ."));
    assert!(n3.contains("diag:Violation"));
    assert!(n3.contains("MetricEnvelopeViolation"));
}

#[test]
fn clean_upgraded_open_world_emits_zero_violations() {
    let mut tl = DiagnosticTimeline::default();
    tl.update_attention(100.0, [-20.0, 4.0, 28.0], "LocalEnu", "cotter-field-studio", 18);
    tl.record_water(
        200.0,
        "/intenteco/cotter-bend-river/dist/variants/lush-woodland-water.hmc",
        "hmc",
        "river",
        "eucalyptus_blackwater",
        0.94,
        8,
        0,
    );
    tl.record_admitted(
        250.0,
        "attention-stream",
        "eucalyptus-camaldulensis",
        "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.hmc",
        "foliage_lod.wgsl+sggx_microflake.wgsl",
        48,
        None,
        None,
    );
    tl.record_admitted(
        260.0,
        "attention-stream",
        "vintage-windup-camper-1980s",
        "/poiesis/vintage-windup-camper-1980s/dist/vintage-windup-camper-1980s.hmc",
        "mesh.wgsl",
        1,
        Some([1.98, 2.05, 4.15]),
        Some(0.0),
    );
    let violations = tl.evaluate_violations(5000.0);
    assert!(violations.is_empty(), "expected zero violations, got: {violations:?}");
}
