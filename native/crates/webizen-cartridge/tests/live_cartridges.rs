//! Pure-Rust verification suite for live `data/ewm/cartridges/*.q42.yaml` manifests
//! and `site/world/loader-art.q42.yaml` (`0` JSON files, valid digests, CBOR-LD round-trip).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use std::fs;
use std::path::{Path, PathBuf};
use webizen_cartridge::{
    encode_manifest_cborld, parse_index_bytes, parse_manifest_bytes, parse_manifest_cborld,
    parse_yaml_value, sha256_hex, validate_index, validate_manifest,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .expect("repo root")
}

#[test]
fn live_cartridge_directory_has_zero_json_and_valid_manifests() {
    let root = repo_root();
    let dir = root.join("data/ewm/cartridges");
    let mut json_files = Vec::new();
    let mut yaml_manifests = Vec::new();
    for entry in fs::read_dir(&dir).expect("read cartridges dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            json_files.push(path);
        } else if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".cartridge.q42.yaml"))
        {
            yaml_manifests.push(path);
        }
    }
    assert!(
        json_files.is_empty(),
        "Unexpected JSON files in data/ewm/cartridges/: {json_files:?}"
    );
    assert!(
        yaml_manifests.len() >= 4,
        "Expected at least 4 .cartridge.q42.yaml manifests, found {}",
        yaml_manifests.len()
    );

    let index_bytes = fs::read(dir.join("index.q42.yaml")).expect("read index.q42.yaml");
    let index = parse_index_bytes(&index_bytes).expect("parse index.q42.yaml");
    validate_index(&index).expect("validate index.q42.yaml");
    assert_eq!(index.schema, "yaml-ld-q42/v2");

    for entry in &index.available_cartridges {
        assert!(
            entry.url.ends_with(".cartridge.q42.yaml"),
            "Index entry {} must point to .cartridge.q42.yaml, got {}",
            entry.id,
            entry.url
        );
        let rel = entry.url.trim_start_matches('/');
        let file_bytes = fs::read(root.join(rel)).expect("read cartridge manifest file");
        let actual_sha = sha256_hex(&file_bytes);
        assert_eq!(
            actual_sha, entry.sha256,
            "SHA-256 mismatch for cartridge index entry {}",
            entry.id
        );
        let manifest = parse_manifest_bytes(&file_bytes).expect("parse cartridge manifest");
        validate_manifest(&manifest).expect("validate cartridge manifest");

        // Verify deterministic W3C CBOR-LD round-trip
        let cborld = encode_manifest_cborld(&manifest).expect("encode cborld");
        let roundtrip = parse_manifest_cborld(&cborld).expect("decode cborld");
        assert_eq!(roundtrip.id, manifest.id);
        assert_eq!(roundtrip.schema, manifest.schema);

        // Verify local .q42 / .vibe resource pins when present on disk
        for res in manifest
            .q42_volumes
            .iter()
            .chain(manifest.vibe_scripts.iter())
        {
            if let Some(local_rel) = res.url.strip_prefix('/') {
                let candidate =
                    if local_rel.starts_with("realms/") || local_rel.starts_with("world/") {
                        root.join("site").join(local_rel)
                    } else {
                        root.join(local_rel)
                    };
                if candidate.is_file() && !res.sha256.is_empty() {
                    let bytes = fs::read(&candidate).expect("read pinned local resource");
                    assert_eq!(
                        sha256_hex(&bytes),
                        res.sha256,
                        "Pinned SHA-256 mismatch for {} in cartridge {}",
                        res.url,
                        manifest.id
                    );
                }
            }
        }
    }
}

#[test]
fn loader_art_is_q42_yaml_and_no_json_exists() {
    let root = repo_root();
    assert!(
        !root.join("site/world/loader-art.json").exists(),
        "Legacy site/world/loader-art.json must be removed"
    );
    let yaml_bytes =
        fs::read(root.join("site/world/loader-art.q42.yaml")).expect("read loader-art.q42.yaml");
    let doc: serde_json::Value =
        parse_yaml_value(&yaml_bytes).expect("parse loader-art.q42.yaml");
    assert_eq!(doc["schema"], "yaml-ld-q42/v2");
    assert!(
        doc["marks"].as_array().is_some_and(|a| !a.is_empty()),
        "loader-art.q42.yaml must contain marks"
    );
    assert!(
        doc["art"].as_object().is_some_and(|o| !o.is_empty()),
        "loader-art.q42.yaml must contain art entries"
    );
}
