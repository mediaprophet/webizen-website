// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//!
//! Unit tests against the live Wave 1 published JSON manifests.

use super::*;
use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("..")
}

fn read_manifest(relative_path: &str) -> String {
    let path = repo_root().join(relative_path);
    fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()))
}

#[test]
fn loads_unified_world_index_150_zones_and_queries() {
    let raw = read_manifest("data/ewm/plenum-world-index.q42.yaml");
    let yaml_body = raw.split_once("\n---\n").map(|(_, b)| b).unwrap_or(&raw);
    let index: UnifiedWorldIndex =
        serde_yaml::from_str(yaml_body).expect("parse plenum-world-index.q42.yaml");

    assert_eq!(index.zones.len(), 150, "expected 150 spatial zones");
    assert_eq!(index.summary.total_zones, 150);
    assert!(
        index.zones.iter().all(|z| z.zone_id != "__pycache__"),
        "__pycache__ must not appear as a spatial zone"
    );

    // Haversine proximity query around Cotter / Canberra (-35.3247, 148.9438).
    let near_cotter = index.zones_within_radius_km(-35.3247, 148.9438, 30.0);
    assert!(
        !near_cotter.is_empty(),
        "expected zones within 30 km of Cotter anchor"
    );
    let far_south = index.zones_within_radius_km(-89.5, 0.0, 10.0);
    assert!(far_south.is_empty(), "expected no zones at South Pole");

    // Epoch queries across all three HistoricalEpochClock eras.
    for epoch in ["Pre-2013", "2013-2026", "2027+"] {
        let matching = index.zones_for_epoch(epoch);
        assert!(
            !matching.is_empty(),
            "expected zones tagged for epoch {epoch}"
        );
    }
}

#[test]
fn loads_era_fleet_registry_4_vehicles() {
    let raw = read_manifest("data/ewm/plenum/era-fleet-descriptors.json");
    let fleet =
        EraFleetRegistry::from_json_str(&raw).expect("parse era-fleet-descriptors.json");

    assert_eq!(fleet.vehicles.len(), 4, "expected 4 era vehicles");
    assert_eq!(fleet.fleet_count, 4);
    for slug in [
        "compact-cabriolet-1998-red",
        "awd-estate-wagon-1996-white",
        "crosscountry-estate-wagon-2006-grey",
        "touring-estate-wagon-2009-silver",
    ] {
        let vehicle = fleet
            .find_vehicle(slug)
            .unwrap_or_else(|| panic!("missing vehicle {slug}"));
        assert!(vehicle.asset.cotter_10d_url.ends_with(".10d"));
        assert_eq!(vehicle.asset.sha256.len(), 64);
    }
    assert!(fleet.find_vehicle("nonexistent-vehicle").is_none());
}

#[test]
fn loads_buddy_companion_profile_and_sockets() {
    let raw = read_manifest("data/ewm/plenum/buddy-companion-profile.json");
    let buddy =
        BuddyCompanionProfile::from_json_str(&raw).expect("parse buddy-companion-profile.json");

    assert_eq!(buddy.did, "did:q42:companion:buddy");
    assert_eq!(buddy.slug, "canis-lupus-familiaris-border-collie");
    assert!(buddy.cotter_10d_url().ends_with(".10d"));
    assert_eq!(buddy.asset_sha256().len(), 64);

    assert_eq!(buddy.gaze_and_proxemics.greet_radius_m, 12.0);
    assert_eq!(buddy.gaze_and_proxemics.play_radius_m, 6.0);
    assert!(buddy.gaze_and_proxemics.heel_follow_min_m < buddy.gaze_and_proxemics.heel_follow_max_m);

    assert_eq!(buddy.riding_sockets.self_sockets.len(), 3);
    assert_eq!(buddy.riding_sockets.vehicle_mount_sockets.len(), 2);
    assert_eq!(
        buddy
            .mount_socket_for_vehicle("compact-cabriolet-1998-red")
            .map(|s| s.socket_id.as_str()),
        Some("socket_passenger_buddy")
    );
    assert_eq!(
        buddy
            .mount_socket_for_vehicle("crosscountry-estate-wagon-2006-grey")
            .map(|s| s.socket_id.as_str()),
        Some("socket_wagon_dog_bay")
    );
}

#[test]
fn loads_audio_cue_registry_8_cues_within_spl_cap() {
    let raw = read_manifest("data/ewm/plenum/audio-cues.json");
    let registry = AudioCueRegistry::from_json_str(&raw).expect("parse audio-cues.json");

    assert_eq!(registry.cues.len(), 8, "expected 8 spatial audio cues");
    assert_eq!(registry.cue_count, 8);
    assert!(
        registry.all_within_spl_cap(ACOUSTIC_SPL_CAP_MAX_DBFS),
        "every audio cue must be <= -6.0 dBFS"
    );
    for cue in &registry.cues {
        assert!(
            cue.peak_dbfs <= ACOUSTIC_SPL_CAP_MAX_DBFS,
            "cue {} peak_dbfs {} exceeds -6.0 dBFS",
            cue.id,
            cue.peak_dbfs
        );
        assert!(
            cue.acoustic_spl_cap_dbfs <= ACOUSTIC_SPL_CAP_MAX_DBFS,
            "cue {} cap {} exceeds -6.0 dBFS",
            cue.id,
            cue.acoustic_spl_cap_dbfs
        );
    }

    assert!(
        registry.all_canonical_qac_urls(),
        "every audio cue must point to a canonical .qac URL with zero .wav paths"
    );

    let magpie = registry
        .resolve_cue("gymnorhina-tibicen", "active")
        .expect("resolve magpie active cue");
    assert_eq!(magpie.cue_id, "magpie-carol");
    assert!(magpie.url.ends_with("/gymnorhina-tibicen-call.qac"));
    assert!(magpie.url.starts_with("https://raw.githubusercontent.com/intenteco/gymnorhina-tibicen/"));
    assert_eq!(magpie.attenuation_radius_m, 45.0);
    assert_eq!(magpie.acoustic_spl_cap_dbfs, -6.0);

    let kookaburra = registry
        .resolve_cue("dacelo-novaeguineae", "active")
        .expect("resolve kookaburra active cue");
    assert!(kookaburra.url.ends_with("/dacelo-novaeguineae-call.qac"));

    let vehicle_idle = registry
        .resolve_cue("compact-cabriolet-1998-red", "idle")
        .expect("resolve era vehicle idle cue");
    assert_eq!(vehicle_idle.cue_id, "era-car-idle");
    assert!(vehicle_idle.url.ends_with("/compact-cabriolet-1998-red-idle.qac"));
    assert!(vehicle_idle.loop_playback);
}

#[test]
fn loads_civics_counterfactual_zone_2_branches_4_charters() {
    let raw = read_manifest("data/ewm/plenum/civics-au-zone-manifest.json");
    let zone = CivicsCounterfactualZone::from_json_str(&raw)
        .expect("parse civics-au-zone-manifest.json");

    assert_eq!(zone.branches.len(), 2, "expected 2 civics branches");
    assert_eq!(
        zone.custodianship_charters.len(),
        4,
        "expected 4 custodianship charters"
    );
    assert_eq!(zone.fiscal_invariant.total_allocation_amount, 2_400_000);

    let branch_a = zone
        .branch_by_code("BRANCH-A-ADMIN-LOOP")
        .expect("Branch A present");
    let branch_b = zone
        .branch_by_code("BRANCH-B-COMMUNITY-GROUNDS-AERMP")
        .expect("Branch B present");
    assert!(!branch_a.satisfies_material_dignity_floor);
    assert!(branch_b.satisfies_material_dignity_floor);
    assert!(branch_b.direct_material_commons_ratio > branch_a.direct_material_commons_ratio);
    assert!(branch_b.subsystems.values().all(CivicsSubsystemSpec::is_enabled));

    let conditional = zone
        .charter_by_code("CHARTER-03-CONDITIONAL-CIVIC-HANDOVER")
        .expect("Charter 03 present");
    assert!(conditional.revert_trigger_enabled);
    assert_eq!(
        conditional.revert_target_charter.as_deref(),
        Some("charter:CommunityLandTrust")
    );
}
