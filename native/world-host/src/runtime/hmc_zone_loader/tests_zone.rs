//! Unit tests for zone manifest and spatial directory Q42 parsing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::zone_q42::{OCS_NS, RDFS_LABEL_IRI, RDF_TYPE_IRI};
use super::*;
use crate::runtime::knowledge::QuinIndex;
use std::collections::BTreeMap;

#[test]
fn zone_manifest_parses_and_filters_by_epoch() {
    let mut idx: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let zone = "<https://webizen.au/zones/community-grounds>";
    idx.insert(
        (zone.into(), format!("<{RDF_TYPE_IRI}>")),
        vec![format!("<{OCS_NS}ZoneManifest>")],
    );
    idx.insert(
        (zone.into(), format!("<{OCS_NS}id>")),
        vec!["\"community-grounds\"".into()],
    );
    idx.insert(
        (zone.into(), format!("<{RDFS_LABEL_IRI}>")),
        vec!["\"Community Grounds\"".into()],
    );
    idx.insert(
        (zone.into(), format!("<{OCS_NS}hasEpoch>")),
        vec![
            "\"palaeo\"".into(),
            "\"pastoral\"".into(),
            "\"recent\"".into(),
            "\"present\"".into(),
            "\"nearFuture\"".into(),
        ],
    );

    let bay = "<https://webizen.au/zones/community-grounds/placement/bay-1>";
    idx.insert(
        (bay.into(), format!("<{RDF_TYPE_IRI}>")),
        vec![format!("<{OCS_NS}ZonePlacement>")],
    );
    idx.insert(
        (bay.into(), format!("<{OCS_NS}id>")),
        vec!["\"powered-site-bay-1\"".into()],
    );
    idx.insert(
        (bay.into(), format!("<{OCS_NS}slug>")),
        vec!["\"powered-site-bay\"".into()],
    );
    idx.insert(
        (bay.into(), format!("<{OCS_NS}hmcUrl>")),
        vec!["\"/poiesis/community-powered-site-bay/dist/community-powered-site-bay.hmc\"".into()],
    );
    idx.insert(
        (bay.into(), format!("<{OCS_NS}epochViewport>")),
        vec!["\"nearFuture\"".into()],
    );
    idx.insert(
        (bay.into(), format!("<{OCS_NS}x>")),
        vec!["\"332.5\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (bay.into(), format!("<{OCS_NS}y>")),
        vec!["\"5.2\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (bay.into(), format!("<{OCS_NS}z>")),
        vec!["\"54.0\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (bay.into(), format!("<{OCS_NS}yawRad>")),
        vec!["\"1.5707963\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (bay.into(), format!("<{OCS_NS}scale>")),
        vec!["\"1.0\"^^<http://www.w3.org/2001/XMLSchema#double>".into()],
    );
    idx.insert(
        (bay.into(), format!("<{OCS_NS}parentRackId>")),
        vec!["\"microgrid-rack-a\"".into()],
    );
    idx.insert(
        (bay.into(), format!("<{OCS_NS}bayIndex>")),
        vec!["\"1\"^^<http://www.w3.org/2001/XMLSchema#integer>".into()],
    );

    let tree = "<https://webizen.au/zones/community-grounds/placement/wattle-1>";
    idx.insert(
        (tree.into(), format!("<{OCS_NS}id>")),
        vec!["\"acacia-pycnantha-1\"".into()],
    );
    idx.insert(
        (tree.into(), format!("<{OCS_NS}slug>")),
        vec!["\"acacia-pycnantha\"".into()],
    );
    idx.insert(
        (tree.into(), format!("<{OCS_NS}hmcUrl>")),
        vec!["\"/intenteco/acacia-pycnantha/dist/acacia-pycnantha.hmc\"".into()],
    );
    idx.insert(
        (tree.into(), format!("<{OCS_NS}epochViewport>")),
        vec!["\"all\"".into()],
    );

    let qi = QuinIndex { index: idx, rows: 17 };
    let manifest = parse_zone_placements_from_quin_index(&qi);
    assert_eq!(manifest.id, "community-grounds");
    assert_eq!(manifest.epochs.len(), 5);
    assert_eq!(manifest.placements.len(), 2);

    let present = manifest.placements_for_epoch("present");
    assert_eq!(present.len(), 1);
    assert_eq!(present[0].id, "acacia-pycnantha-1");

    let palaeo = manifest.placements_for_epoch("palaeo");
    assert_eq!(palaeo.len(), 1);
    assert_eq!(palaeo[0].id, "acacia-pycnantha-1");

    let future = manifest.placements_for_epoch("nearFuture");
    assert_eq!(future.len(), 2);
    let bay_rec = future
        .iter()
        .find(|r| r.id == "powered-site-bay-1")
        .expect("bay in nearFuture");
    assert_eq!(bay_rec.parent_rack_id.as_deref(), Some("microgrid-rack-a"));
    assert_eq!(bay_rec.bay_index, Some(1));
    assert!((bay_rec.position[0] - 332.5).abs() < 1e-6);

    let runtime_p = placement_from_zone_record(bay_rec);
    assert_eq!(runtime_p.id, "powered-site-bay-1");
    assert!((runtime_p.translation[0] - 332.5).abs() < 1e-6);
}

#[test]
fn spatial_directory_parses_zones_and_kits() {
    let mut idx: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let dir = "<https://webizen.au/spatial/directory>";
    idx.insert(
        (dir.into(), format!("<{RDF_TYPE_IRI}>")),
        vec![format!("<{OCS_NS}SpatialDirectory>")],
    );

    let item = "<https://webizen.au/spatial/zone/community-grounds>";
    idx.insert(
        (item.into(), format!("<{RDF_TYPE_IRI}>")),
        vec![format!("<{OCS_NS}SpatialZone>")],
    );
    idx.insert(
        (item.into(), format!("<{OCS_NS}id>")),
        vec!["\"community-grounds\"".into()],
    );
    idx.insert(
        (item.into(), format!("<{OCS_NS}title>")),
        vec!["\"Cotter Community Grounds\"".into()],
    );
    idx.insert(
        (item.into(), format!("<{OCS_NS}hmcUrl>")),
        vec!["\"/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc\"".into()],
    );
    idx.insert(
        (item.into(), format!("<{OCS_NS}hasEpoch>")),
        vec!["\"present\"".into(), "\"nearFuture\"".into()],
    );

    let qi = QuinIndex { index: idx, rows: 6 };
    let parsed = parse_spatial_directory(&qi);
    assert_eq!(parsed.directory_uri, "https://webizen.au/spatial/directory");
    assert_eq!(parsed.entries.len(), 1);
    assert_eq!(parsed.entries[0].id, "community-grounds");
    assert_eq!(
        parsed.entries[0].hmc_url.as_deref(),
        Some("/poiesis/community-grounds-kit/dist/zones/community-grounds.hmc")
    );
    assert_eq!(parsed.entries[0].epochs, vec!["present", "nearFuture"]);
}

#[test]
fn zone_manifest_parses_epistemic_wgs84_branch_and_bitemporal_fields() {
    use crate::runtime::epistemic_grid::EpistemicClass;
    use crate::runtime::plenum_world::ScenarioBranch;

    let mut idx: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let zone = "<https://webizen.au/zones/test-sem>";
    idx.insert(
        (zone.into(), format!("<{RDF_TYPE_IRI}>")),
        vec![format!("<{OCS_NS}ZoneManifest>")],
    );
    idx.insert(
        (zone.into(), format!("<{OCS_NS}id>")),
        vec!["\"test-sem\"".into()],
    );
    let rec = "<https://webizen.au/zones/test-sem/placement/solar-2035>";
    idx.insert(
        (rec.into(), format!("<{RDF_TYPE_IRI}>")),
        vec![format!("<{OCS_NS}ZonePlacement>")],
    );
    idx.insert(
        (rec.into(), format!("<{OCS_NS}id>")),
        vec!["\"solar-2035\"".into()],
    );
    idx.insert(
        (rec.into(), format!("<{OCS_NS}hmcUrl>")),
        vec!["\"/poiesis/solar-array-three/dist/solar-array-three.hmc\"".into()],
    );
    idx.insert(
        (rec.into(), format!("<{OCS_NS}wgs84LatDeg>")),
        vec!["\"-35.324045\"".into()],
    );
    idx.insert(
        (rec.into(), format!("<{OCS_NS}wgs84LonDeg>")),
        vec!["\"148.951647\"".into()],
    );
    idx.insert(
        (rec.into(), format!("<{OCS_NS}wgs84AltM>")),
        vec!["\"483.5\"".into()],
    );
    idx.insert(
        (rec.into(), format!("<{OCS_NS}epistemicClass>")),
        vec!["\"Hypothesis\"".into()],
    );
    idx.insert(
        (rec.into(), format!("<{OCS_NS}scenarioBranch>")),
        vec!["\"cooperative-commons-2050\"".into()],
    );
    idx.insert(
        (rec.into(), format!("<{OCS_NS}validFromYear>")),
        vec!["\"2027\"".into()],
    );
    idx.insert(
        (rec.into(), format!("<{OCS_NS}validToYear>")),
        vec!["\"2050\"".into()],
    );
    idx.insert(
        (rec.into(), format!("<{OCS_NS}ocsFrameId>")),
        vec!["\"canberra-public-reference\"".into()],
    );

    let qi = QuinIndex { index: idx, rows: 13 };
    let manifest = parse_zone_placements_from_quin_index(&qi);
    assert_eq!(manifest.placements.len(), 1);
    let p = &manifest.placements[0];
    assert_eq!(p.wgs84, Some([-35.324045, 148.951647, 483.5]));
    assert_eq!(p.epistemic_class, EpistemicClass::Hypothesis);
    assert_eq!(p.scenario_branch, Some(ScenarioBranch::CooperativeCommons2050));
    assert_eq!(p.valid_from_year, Some(2027));
    assert_eq!(p.valid_to_year, Some(2050));
    assert_eq!(p.ocs_frame_id.as_deref(), Some("canberra-public-reference"));
}
