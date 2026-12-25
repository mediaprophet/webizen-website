//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Unit tests for `runtime::textures`.

use super::*;

#[test]
fn detects_png_jpeg_and_ktx2_magic_headers() {
    assert_eq!(
        detect_texture_mime(b"\x89PNG\r\n\x1a\n\x00\x00"),
        Some("image/png")
    );
    assert_eq!(
        detect_texture_mime(&[0xff, 0xd8, 0xff, 0xe0]),
        Some("image/jpeg")
    );
    assert_eq!(
        detect_texture_mime(b"\xabKTX 20\xbb\r\n\x1a\n\x00\x00\x00\x00"),
        Some("image/ktx2")
    );
    assert_eq!(detect_texture_mime(b"NOTATEXTURE"), None);
}

#[test]
fn probes_multi_kingdom_roles_and_skips_fauna_without_species_list() {
    let digest = [0x42u8; 32];

    let flora = candidate_texture_urls_for_asset(
        &digest,
        Some("/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis-pbr.10d"),
        Some("flora"),
        0,
        false,
    );
    assert!(flora
        .iter()
        .any(|u| u.ends_with("/dist/foliage-albedo.png")));
    assert!(flora
        .iter()
        .any(|u| u.ends_with("/dist/foliage-albedo.ktx2")));
    assert!(flora
        .iter()
        .any(|u| u.ends_with("/previews/bark-albedo.png")));

    let fungi = candidate_texture_urls_for_asset(
        &digest,
        Some("/intenteco/omphalotus-nidiformis/dist/omphalotus-nidiformis.10d"),
        Some("fungi"),
        1,
        true,
    );
    assert_eq!(
        fungi[0],
        "/intenteco/omphalotus-nidiformis/dist/sporocarp-normal.ktx2"
    );
    assert!(fungi
        .iter()
        .any(|u| u.ends_with("/dist/mycelium-normal.png")));

    let lichen = candidate_texture_urls_for_asset(
        &digest,
        Some("/intenteco/xanthoparmelia-semipinnata/dist/xanthoparmelia-semipinnata.10d"),
        Some("lichen"),
        2,
        false,
    );
    assert!(lichen
        .iter()
        .any(|u| u.ends_with("/dist/thallus-orm.png")));

    let kelp = candidate_texture_urls_for_asset(
        &digest,
        Some("/intenteco/macrocystis-pyrifera/dist/macrocystis-pyrifera.10d"),
        Some("kelp"),
        0,
        false,
    );
    assert!(kelp
        .iter()
        .any(|u| u.ends_with("/dist/frond-albedo.png")));

    let poiesis = candidate_texture_urls_for_asset(
        &digest,
        Some("/poiesis/cotter-bench/dist/cotter-bench.10d"),
        None,
        1,
        false,
    );
    assert!(poiesis
        .iter()
        .any(|u| u.ends_with("/dist/surface-normal.png")));

    let fauna = candidate_texture_urls_for_asset(
        &digest,
        Some("/intenteco/any-terrestrial-taxon/dist/taxon.10d"),
        Some("fauna"),
        0,
        false,
    );
    assert!(fauna.is_empty());

    assert_eq!(
        extract_slug_from_asset_url("/intenteco/sphagnum-cristatum/dist/sphagnum.10d").as_deref(),
        Some("sphagnum-cristatum")
    );
}
