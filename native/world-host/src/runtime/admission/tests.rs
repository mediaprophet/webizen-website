//! Unit tests for asset URL allowlist, SHA-256 + magic checks, and QECP admission.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use crate::qecp_signatures::{QecpSignatureAlg, QecpSigningKeypair};

const SAMPLE_SHA: &str =
    "cc3a64a0353469776de571c27994425226ed92f7507b1b5c1de3bfd473777340";

#[test]
fn allows_tier1_same_origin_and_tier2_cors_mirrors() {
    let allow = default_allowlist();
    assert!(is_allowed_asset_url(
        "/data/ewm/realms/field-studio-camp.q42",
        &allow
    ));
    assert!(is_allowed_asset_url(
        "/poiesis/station-wagon-field-car/dist/station-wagon-field-car-pbr.10d",
        &allow
    ));
    assert!(is_allowed_asset_url(
        "https://raw.githubusercontent.com/qualia-poiesis/station-wagon-field-car/main/dist/station-wagon-field-car-pbr.10d",
        &allow
    ));
    assert!(is_allowed_asset_url(
        "/packages/woodland/organ.10d",
        &allow
    ));
    assert!(is_allowed_asset_url("/data/ewm/species-catalog.q42", &allow));
    assert!(is_allowed_asset_url(
        "/intenteco/eucalyptus-camaldulensis/dist/eucalyptus-camaldulensis.10d",
        &allow
    ));
    assert!(is_allowed_asset_url(
        "https://raw.githubusercontent.com/intenteco/eucalyptus-camaldulensis/main/dist/lods/eucalyptus-camaldulensis-lod1.10d",
        &allow
    ));
    assert!(is_allowed_asset_url(
        "https://raw.githubusercontent.com/humancentrichealth/anatomyAtlas-adult-male/main/dist/adult-male-hero-v2-emf.10d",
        &allow
    ));
    assert!(is_allowed_asset_url(
        "https://raw.githubusercontent.com/humancentrichealth/anatomyAtlas-heart/main/dist/heart-v2-emf.10d",
        &allow
    ));
    assert!(is_allowed_asset_url(
        "https://assets.webizen.au/intenteco/eucalyptus-camaldulensis/dist/taxon.q42",
        &allow
    ));
    assert!(!is_allowed_asset_url(
        "https://r2.intenteco.org/intenteco/eucalyptus-camaldulensis/dist/field.emf",
        &allow
    ));
}

#[test]
fn rejects_github_releases_cleartext_traversal_and_unknown_hosts() {
    let allow = default_allowlist();
    assert!(!is_allowed_asset_url(
        "https://github.com/intenteco/eucalyptus-camaldulensis/releases/download/v1/tree.10d",
        &allow
    ));
    assert!(!is_allowed_asset_url(
        "http://raw.githubusercontent.com/intenteco/tree/main/dist/tree.10d",
        &allow
    ));
    assert!(!is_allowed_asset_url(
        "/intenteco/../etc/passwd",
        &allow
    ));
    assert!(!is_allowed_asset_url(
        "/intenteco/eucalyptus-camaldulensis/dist\\tree.10d",
        &allow
    ));
    assert!(!is_allowed_asset_url(
        "//raw.githubusercontent.com/intenteco/tree/main/dist/tree.10d",
        &allow
    ));
    assert!(!is_allowed_asset_url(
        "https://evil.example.com/intenteco/tree.10d",
        &allow
    ));
    assert!(!is_allowed_asset_url(
        "https://assets.webizen.au.evil.com/tree.10d",
        &allow
    ));
    assert!(!is_allowed_asset_url(
        "https://raw.githubusercontent.com@evil.com/intenteco/tree.10d",
        &allow
    ));
}

#[test]
fn resolves_intenteco_tier1_before_tier2_mirrors() {
    let allow = default_allowlist();
    let candidates = resolve_asset_candidates(
        "/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-lod1.10d",
        SAMPLE_SHA,
        &allow,
    )
    .expect("should resolve");
    assert_eq!(
        candidates[0],
        "/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-lod1.10d"
    );
    assert_eq!(
        candidates[1],
        "https://raw.githubusercontent.com/intenteco/eucalyptus-camaldulensis/main/dist/lods/eucalyptus-camaldulensis-lod1.10d"
    );
    assert_eq!(
        candidates[2],
        "https://assets.webizen.au/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-lod1.10d"
    );
    assert_eq!(candidates.len(), 3);
}

#[test]
fn resolves_remote_raw_url_with_local_tier1_first() {
    let allow = default_allowlist();
    let candidates = resolve_asset_candidates(
        "https://raw.githubusercontent.com/intenteco/banksia-integrifolia/main/dist/taxon.q42",
        SAMPLE_SHA,
        &allow,
    )
    .expect("should resolve");
    assert_eq!(
        candidates[0],
        "/intenteco/banksia-integrifolia/dist/taxon.q42"
    );
    assert_eq!(
        candidates[1],
        "https://raw.githubusercontent.com/intenteco/banksia-integrifolia/main/dist/taxon.q42"
    );
}

#[test]
fn rejects_resolution_without_valid_sha256_or_with_forbidden_url() {
    let allow = default_allowlist();
    assert!(resolve_asset_candidates("/intenteco/a/dist/a.10d", "not-a-sha", &allow).is_err());
    assert!(resolve_asset_candidates(
        "https://github.com/intenteco/a/releases/download/v1/a.10d",
        SAMPLE_SHA,
        &allow
    )
    .is_err());
    assert!(resolve_asset_candidates("/packages/../secret.q42", SAMPLE_SHA, &allow).is_err());
}

#[test]
fn verifies_sha256_and_magic_for_all_five_container_formats() {
    let cases: &[(&str, &[u8], AssetFormat)] = &[
        ("tree.10d", b"10d\0payload-10d", AssetFormat::TenD),
        ("catalog.q42", b"Q42\0\x04\x00\x1b\x00payload", AssetFormat::Q42),
        ("field.emf", b"Q42EMF64payload", AssetFormat::Emf),
        ("substrate.m64", b"m64\0payload", AssetFormat::M64),
        ("call.qac", b"qac\0\0\0\0\0payload", AssetFormat::Qac),
    ];
    for (path, payload, expected_fmt) in cases {
        let digest = sha256_hex(payload);
        let got = verify_sha256_and_magic("test", path, payload, &digest)
            .expect("valid payload must pass");
        assert_eq!(got, *expected_fmt);

        // Corrupt digest fails closed.
        let bad_digest = "0".repeat(64);
        assert!(verify_sha256_and_magic("test", path, payload, &bad_digest).is_err());

        // Corrupt magic fails closed even with matching digest.
        let bad_bytes = b"BAD!magic1234567";
        let bad_magic_sha = sha256_hex(bad_bytes);
        assert!(verify_sha256_and_magic("test", path, bad_bytes, &bad_magic_sha).is_err());
    }
}

#[test]
fn verifies_qecp_hybrid_asset_admission_and_rejects_classical_or_tampered() {
    let payload = b"Q42\0\x04\x00\x1b\x00pack-ontology-volume";
    for alg in [
        QecpSignatureAlg::Ed25519MlDsa87,
        QecpSignatureAlg::Ed25519MlDsa65,
    ] {
        let kp = QecpSigningKeypair::from_domain_label(alg, "did:webizen:asset-publisher")
            .expect("keygen");
        let (digest, sig_hex) = sign_qecp_asset_admission(
            "pack-q42",
            "/data/ewm/packs/civics-welfare/civics-welfare.q42",
            payload,
            &kp,
        )
        .expect("sign asset");

        let (fmt, verified_alg) = verify_qecp_asset_admission(
            "pack-q42",
            "/data/ewm/packs/civics-welfare/civics-welfare.q42",
            payload,
            &digest,
            alg.as_str(),
            &kp.public_key_hex(),
            &sig_hex,
        )
        .expect("valid QECP asset signature must pass");
        assert_eq!(fmt, AssetFormat::Q42);
        assert_eq!(verified_alg, alg);

        // Classical-only "ed25519" is refused.
        assert!(verify_qecp_asset_admission(
            "pack-q42",
            "/data/ewm/packs/civics-welfare/civics-welfare.q42",
            payload,
            &digest,
            "ed25519",
            &kp.public_key_hex(),
            &sig_hex,
        )
        .is_err());

        // Different asset URL with same bytes/digest is refused by QECP preimage binding.
        assert!(verify_qecp_asset_admission(
            "pack-q42",
            "/data/ewm/packs/other/civics-welfare.q42",
            payload,
            &digest,
            alg.as_str(),
            &kp.public_key_hex(),
            &sig_hex,
        )
        .is_err());
    }
}

#[test]
fn resolves_qualia_uris_and_http_urls_with_backwards_compatibility() {
    let allow = default_allowlist();
    for raw_input in [
        "qualia://intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-lod1.10d",
        "qualia://eco-intent/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-lod1.10d",
        "https://webizen.au/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-lod1.10d",
        "http://localhost:8787/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-lod1.10d",
        "http://127.0.0.1:8080/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-lod1.10d",
    ] {
        let candidates =
            resolve_asset_candidates(raw_input, SAMPLE_SHA, &allow).expect("must resolve to HTTP");
        assert_eq!(
            candidates[0],
            "/intenteco/eucalyptus-camaldulensis/dist/lods/eucalyptus-camaldulensis-lod1.10d"
        );
        assert_eq!(
            candidates[1],
            "https://raw.githubusercontent.com/intenteco/eucalyptus-camaldulensis/main/dist/lods/eucalyptus-camaldulensis-lod1.10d"
        );
    }

    // Untrusted remote cleartext HTTP remains rejected.
    assert!(resolve_asset_candidates(
        "http://evil.example/intenteco/eucalyptus-camaldulensis/dist/a.10d",
        SAMPLE_SHA,
        &allow
    )
    .is_err());
}
