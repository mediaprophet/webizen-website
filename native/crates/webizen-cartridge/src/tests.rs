//! Unit tests for `webizen-cartridge`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use crate::{
    decode_sha256_bytes, detect_container_kind, encode_manifest_cborld, encode_manifest_yaml_ld,
    is_known_bioluminescent_fungus, parse_index_bytes, parse_manifest_bytes,
    parse_manifest_yaml_ld, sha256_hex, validate_manifest, verify_sha256, CartridgeAssetSpec,
    CartridgeBiosphereGuild, CartridgeDeck, CartridgeKind, CartridgeManifest, CartridgeRealismRig,
    ContainerKind, TextureDigestEntry, CARTRIDGE_SCHEMA, MAGIC_10D, MAGIC_CBORLD, MAGIC_EMF,
    MAGIC_HMC, MAGIC_M64, MAGIC_Q42, MAGIC_QAC, YAML_LD_Q42_SCHEMA,
};

fn base_manifest(id: &str, kind: CartridgeKind, sha: &str, url: &str) -> CartridgeManifest {
    CartridgeManifest {
        ld_context: None,
        ld_id: None,
        ld_type: None,
        schema: CARTRIDGE_SCHEMA.into(),
        license_policy: Some("PC-PAYDOWN-1.0".into()),
        maturity_tier: Some("M1".into()),
        id: id.into(),
        title: format!("Cartridge {id}"),
        version: "1.0.0".into(),
        kind,
        multi_scale_layers: Vec::new(),
        origin_wgs84: Some([-35.29, 149.07, 541.0]),
        q42_volumes: Vec::new(),
        vibe_scripts: Vec::new(),
        hmc_bundles: Vec::new(),
        assets: vec![CartridgeAssetSpec {
            id: "terrain-lod0".into(),
            url: url.into(),
            remote_url: None,
            sha256: sha.into(),
            bytes: 128,
            triangles: 12,
            role: "terrain".into(),
            organ_slug: None,
            frame_id: None,
            mesh_id: None,
            design_did: None,
            usri: None,
            authored_radius: None,
            scale_from_node_radius: None,
            bilateral_pair: Vec::new(),
        }],
        texture_digests: vec![TextureDigestEntry {
            sha256: "cbfbdc9f89885b2390146928156051a8d1262f89218f100f7f422e329bf016b0".into(),
            role: 0,
            candidates: vec!["/intenteco/cotter-bend-terrain/dist/textures/terrain-albedo.png".into()],
            label: "terrain-albedo".into(),
        }],
        species: Vec::new(),
        temporal_events: Vec::new(),
        archival_plates: Vec::new(),
        realism_rig: None,
        qecp_signature: None,
    }
}

#[test]
fn parses_and_validates_manifest_json() {
    let sha = "35a7b88a71da162efb5a6639760981634d368b5eb7fcf193a4798ca8c455fd37";
    let m = base_manifest(
        "cotter-test",
        CartridgeKind::RealmWorld,
        sha,
        "/intenteco/cotter-bend-terrain/dist/terrain.10d",
    );
    let json = serde_json::to_string(&m).expect("serialize");
    let mut deck = CartridgeDeck::new();
    let receipt = deck
        .mount_manifest_json(&json, "boot:index", false)
        .expect("mount");
    assert_eq!(receipt.id, "cotter-test");
    assert_eq!(deck.registry().expected_sha256("terrain-lod0"), Some(sha));
    assert_eq!(deck.registry().assets_by_role("terrain").len(), 1);
}

#[test]
fn rejects_bad_sha_traversal_and_disallowed_vocabulary() {
    let mut bad_sha = base_manifest(
        "bad-sha",
        CartridgeKind::HmcBundle,
        "deadbeef",
        "/data/ok.10d",
    );
    assert!(validate_manifest(&bad_sha).is_err());

    bad_sha.assets[0].sha256 =
        "35a7b88a71da162efb5a6639760981634d368b5eb7fcf193a4798ca8c455fd37".into();
    bad_sha.assets[0].url = "/intenteco/../secret.10d".into();
    assert!(validate_manifest(&bad_sha).is_err());

    bad_sha.assets[0].url = "http://insecure.example/a.10d".into();
    assert!(validate_manifest(&bad_sha).is_err());

    bad_sha.assets[0].url = "/data/ok.10d".into();
    let disallowed = core::str::from_utf8(&[
        0x53, 0x6f, 0x76, 0x65, 0x72, 0x65, 0x69, 0x67, 0x6e,
    ])
    .expect("utf8");
    bad_sha.title = format!("Rejected {disallowed} Pack");
    assert!(validate_manifest(&bad_sha).is_err());
}

#[test]
fn overlay_precedence_and_eject_restoration() {
    let boot_sha = "1111111111111111111111111111111111111111111111111111111111111111";
    let explicit_sha = "2222222222222222222222222222222222222222222222222222222222222222";
    let overlay_sha = "3333333333333333333333333333333333333333333333333333333333333333";

    let mut deck = CartridgeDeck::new();
    deck.mount_manifest(
        base_manifest("boot-pack", CartridgeKind::RealmWorld, boot_sha, "/data/a.10d"),
        "boot:index",
        false,
    )
    .expect("boot");
    deck.mount_manifest(
        base_manifest(
            "explicit-pack",
            CartridgeKind::TerrainCatchment,
            explicit_sha,
            "/data/b.10d",
        ),
        "user:file",
        false,
    )
    .expect("explicit");
    assert_eq!(
        deck.registry().expected_sha256("terrain-lod0"),
        Some(explicit_sha)
    );

    deck.mount_manifest(
        base_manifest(
            "overlay-pack",
            CartridgeKind::UserOverlay,
            overlay_sha,
            "/data/c.10d",
        ),
        "user:overlay",
        true,
    )
    .expect("overlay");
    assert_eq!(
        deck.registry().expected_sha256("terrain-lod0"),
        Some(overlay_sha)
    );

    // Re-mounting a boot cartridge later must NOT outrank UserOverlay.
    let late_boot_sha = "4444444444444444444444444444444444444444444444444444444444444444";
    deck.mount_manifest(
        base_manifest("late-boot", CartridgeKind::RealmWorld, late_boot_sha, "/data/d.10d"),
        "boot:late",
        false,
    )
    .expect("late boot");
    assert_eq!(
        deck.registry().expected_sha256("terrain-lod0"),
        Some(overlay_sha)
    );

    // Ejecting overlay restores explicit mount.
    let ejected = deck.eject_cartridge("overlay-pack").expect("eject");
    assert!(ejected.ejected && ejected.registry_rebuilt);
    assert_eq!(
        deck.registry().expected_sha256("terrain-lod0"),
        Some(explicit_sha)
    );

    // Ejecting explicit restores late-boot (newer boot slot).
    deck.eject_cartridge("explicit-pack").expect("eject explicit");
    assert_eq!(
        deck.registry().expected_sha256("terrain-lod0"),
        Some(late_boot_sha)
    );
}

#[test]
fn texture_digest_lookup_by_hex_and_bytes() {
    let hex = "cbfbdc9f89885b2390146928156051a8d1262f89218f100f7f422e329bf016b0";
    let raw = decode_sha256_bytes(hex).expect("decode digest");
    let mut deck = CartridgeDeck::new();
    deck.mount_manifest(
        base_manifest("tex-pack", CartridgeKind::RealmWorld, hex, "/data/t.10d"),
        "boot:index",
        false,
    )
    .expect("mount");
    let expected = "/intenteco/cotter-bend-terrain/dist/textures/terrain-albedo.png";
    assert_eq!(
        deck.registry()
            .texture_candidates_hex(&hex.to_ascii_uppercase())
            .map(|c| c[0].as_str()),
        Some(expected)
    );
    assert_eq!(
        deck.registry()
            .texture_candidates_bytes(&raw)
            .map(|c| c[0].as_str()),
        Some(expected)
    );
}

#[test]
fn detects_raw_containers_and_verifies_sha256() {
    assert_eq!(detect_container_kind(MAGIC_10D), Ok(ContainerKind::TenD));
    assert_eq!(detect_container_kind(MAGIC_HMC), Ok(ContainerKind::Hmc));
    assert_eq!(detect_container_kind(MAGIC_Q42), Ok(ContainerKind::Q42));
    assert_eq!(detect_container_kind(MAGIC_EMF), Ok(ContainerKind::Emf64));
    assert_eq!(detect_container_kind(MAGIC_M64), Ok(ContainerKind::M64));
    assert_eq!(detect_container_kind(MAGIC_QAC), Ok(ContainerKind::Qac));

    let vibe = b"let x = 42;\n";
    assert_eq!(detect_container_kind(vibe), Ok(ContainerKind::VibeScript));
    let digest = sha256_hex(vibe);
    assert_eq!(verify_sha256(vibe, &digest), Ok(digest));

    let manifest_json = format!(r#"{{"schema":"{CARTRIDGE_SCHEMA}","id":"x"}}"#);
    assert_eq!(
        detect_container_kind(manifest_json.as_bytes()),
        Ok(ContainerKind::CartridgeManifestJson)
    );
    assert!(detect_container_kind(&[0xff, 0x00, 0xfe, 0x01]).is_err());
    assert!(detect_container_kind(b"").is_err());
}

#[test]
fn enforces_deck_slot_and_byte_budgets() {
    let mut deck = CartridgeDeck::with_budgets(1, 8);
    let sha = "1111111111111111111111111111111111111111111111111111111111111111";
    deck.mount_manifest(
        base_manifest("one", CartridgeKind::RealmWorld, sha, "/data/a.10d"),
        "boot:index",
        false,
    )
    .expect("slot 1");
    assert!(deck
        .mount_manifest(
            base_manifest("two", CartridgeKind::RealmWorld, sha, "/data/b.10d"),
            "boot:index",
            false,
        )
        .is_err());
    assert!(deck.mount_raw_container("ok.10d", b"10d\0xxxx").is_ok());
    assert!(deck.mount_raw_container("over.10d", b"10d\0x").is_err());
}

#[test]
fn multi_kingdom_guilds_biolum_and_realism_rig_round_trip() {
    assert_eq!(
        CartridgeBiosphereGuild::from_hint("fungi", None, "omphalotus-nidiformis"),
        CartridgeBiosphereGuild::FungiSporocarpMycelium
    );
    assert!(!CartridgeBiosphereGuild::FungiSporocarpMycelium.has_chlorophyll());
    assert_eq!(
        CartridgeBiosphereGuild::FungiSporocarpMycelium.default_wave_matter_preset(),
        "fungal_chitin_sporocarp"
    );
    assert_eq!(
        CartridgeBiosphereGuild::from_hint("lichen", None, "xanthoparmelia-semipinnata"),
        CartridgeBiosphereGuild::LichenSymbiosis
    );
    assert_eq!(
        CartridgeBiosphereGuild::from_hint("bryophyte", None, "sphagnum-cristatum"),
        CartridgeBiosphereGuild::BryophyteMossLiverwort
    );
    assert_eq!(
        CartridgeBiosphereGuild::from_hint("chromista", None, "macrocystis-pyrifera"),
        CartridgeBiosphereGuild::AquaticMacrophyteKelp
    );
    assert!(is_known_bioluminescent_fungus("omphalotus-nidiformis"));
    assert!(is_known_bioluminescent_fungus("mycena-chlorophos"));
    assert!(!is_known_bioluminescent_fungus("mycena-interrupta"));
    assert!(!is_known_bioluminescent_fungus("amanita-muscaria"));

    let mut manifest = base_manifest(
        "realism-pack",
        CartridgeKind::RealmWorld,
        "1111111111111111111111111111111111111111111111111111111111111111",
        "/data/r.10d",
    );
    manifest.realism_rig = Some(CartridgeRealismRig::default());
    let mut deck = CartridgeDeck::new();
    deck.mount_manifest(manifest, "boot:index", false).expect("mount");
    let rig = deck.registry().realism_rig().expect("realism rig present");
    assert_eq!(rig.techniques_active, 36);
    assert!(rig.aces_filmic);
    assert!(rig.two_sided_foliage_cutout);
}

#[test]
fn yaml_ld_q42_cborld_and_n3_round_trip_and_detection() {
    let yaml_doc = r#"%YAML 1.2
---
"@context":
  "@vocab": "https://ns.civics.au/qualiadb/core#"
  qdb: "https://ns.civics.au/qualiadb/core#"
  qfmt: "https://ns.civics.au/qualiadb/formats#"
  dcat: "http://www.w3.org/ns/dcat#"
"@id": "urn:qualia:cartridge:yaml-test:1.0.0"
"@type":
  - "HypermediaAssetManifest"
  - "dcat:Dataset"
schema: "yaml-ld-q42/v2.1"
id: "yaml-test"
title: "YAML-LD Q42 Cartridge"
version: "1.0.0"
kind: "realm-world"
multi_scale_layers:
  - L0Continuum
  - L1RigidArticulatedPgaXpbd
  - L2SoftBodyFluid
  - L3MolecularChemical
  - L4CellularBiological
  - L5EcologicalGeomorphic
  - L6QuantumPhysics
assets:
  - id: "ring"
    url: "/data/ring.10d"
    sha256: "1111111111111111111111111111111111111111111111111111111111111111"
"#;
    assert_eq!(
        detect_container_kind(yaml_doc.as_bytes()).unwrap(),
        ContainerKind::YamlLdQ42
    );
    let parsed = parse_manifest_yaml_ld(yaml_doc).expect("parse yaml-ld-q42");
    assert_eq!(parsed.schema, crate::YAML_LD_Q42_V21_SCHEMA);
    assert_eq!(parsed.multi_scale_layers.last().map(String::as_str), Some("L6QuantumPhysics"));

    let reencoded_yaml = encode_manifest_yaml_ld(&parsed).expect("encode yaml-ld-q42");
    assert!(reencoded_yaml.starts_with("%YAML 1.2"));
    assert_eq!(parse_manifest_bytes(reencoded_yaml.as_bytes()).unwrap().id, "yaml-test");

    let cborld = encode_manifest_cborld(&parsed).expect("encode cborld");
    assert_eq!(&cborld[0..3], MAGIC_CBORLD);
    assert_eq!(detect_container_kind(&cborld).unwrap(), ContainerKind::CborLd);
    let from_cbor = parse_manifest_bytes(&cborld).expect("decode cborld");
    assert_eq!(from_cbor.id, "yaml-test");

    let n3 = b"@prefix ex: <https://example.org/> .\nex:a ex:b ex:c .\n";
    assert_eq!(detect_container_kind(n3).unwrap(), ContainerKind::N3Logic);

    let vibe = b"module rig;\npure fn ok() -> i64 { return 1; }\n";
    assert_eq!(detect_container_kind(vibe).unwrap(), ContainerKind::VibeScript);

    let mut deck = CartridgeDeck::new();
    let info = deck.mount_raw_container("yaml-test.q42.yaml", yaml_doc.as_bytes()).unwrap();
    assert_eq!(info.kind, "yaml-ld-q42");
    assert_eq!(deck.total_raw_bytes(), 0);
    let receipt = deck.mount_manifest_bytes(yaml_doc.as_bytes(), "boot:yaml", false).unwrap();
    assert_eq!(receipt.id, "yaml-test");
    assert_eq!(deck.eject_cartridge("yaml-test").unwrap().remaining_slots, 0);

    let idx_yaml = r#"%YAML 1.2
---
schema: "yaml-ld-q42/v2"
boot_cartridges:
  - "yaml-test"
available_cartridges:
  - id: "yaml-test"
    title: "YAML-LD Q42 Cartridge"
    kind: "realm-world"
    url: "/data/ewm/cartridges/yaml-test.cartridge.q42.yaml"
    sha256: "2222222222222222222222222222222222222222222222222222222222222222"
    default_boot: true
"#;
    let idx = parse_index_bytes(idx_yaml.as_bytes()).expect("parse index yaml-ld-q42");
    assert_eq!(idx.schema, YAML_LD_Q42_SCHEMA);
    assert_eq!(idx.available_cartridges.len(), 1);
}
