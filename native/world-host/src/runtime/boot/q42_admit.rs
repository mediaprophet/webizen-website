//! Runtime identity verification, Q42 graph admission, and scene/water projection for boot.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::vibe_resolve::{append_space_camp_enhancement_assets, DEFAULT_PUBLIC_REALM_VOLUME, SPATIAL_GRAPH_VOLUME};

pub(super) fn verify_runtime_identity_envelope(runtime_identity: &Value) -> Result<(), String> {
    if runtime_identity["schema"] != "webizen.native-runtime-identity/v1" {
        return Err("Unsupported served native build identity".into());
    }
    let sig_val = runtime_identity
        .get("qecp_signature")
        .filter(|v| !v.is_null())
        .ok_or_else(|| {
            "Runtime identity missing required qecp_signature envelope (fail-closed)".to_string()
        })?;
    let envelope: crate::qecp_signatures::QecpManifestEnvelope =
        serde_json::from_value(sig_val.clone()).map_err(|e| format!("Invalid qecp_signature: {e}"))?;
    let mut unsigned_identity = runtime_identity.clone();
    if let Some(obj) = unsigned_identity.as_object_mut() {
        obj.remove("qecp_signature");
        obj.remove("@context");
        obj.remove("@id");
        obj.remove("@type");
    }
    let preimage = crate::qecp_signatures::canonical_json_bytes(&unsigned_identity)?;
    crate::qecp_signatures::verify_manifest_envelope(
        &envelope,
        crate::qecp_signatures::QECP_CTX_RUNTIME_IDENTITY,
        &preimage,
    )
    .map(|_| ())
}

pub(super) fn verify_wasm_digest_match(
    expected_hex: &str,
    actual_bytes: &[u8],
) -> Result<String, String> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Runtime identity missing valid 64-hex wasm.sha256 digest (fail-closed)".into());
    }
    if actual_bytes.is_empty() {
        return Err("Served .wasm binary is empty (fail-closed)".into());
    }
    let actual = format!("{:x}", Sha256::digest(actual_bytes));
    if actual != expected {
        return Err(format!(
            "Served .wasm SHA-256 mismatch (expected {expected}, got {actual})"
        ));
    }
    Ok(actual)
}

pub(super) async fn load_and_verify_runtime_identity() -> Result<Value, JsValue> {
    let mut runtime_identity: Value =
        yaml_ld_file("/pkg/native-world/runtime-identity.q42.yaml", 512 * 1024).await?;
    verify_runtime_identity_envelope(&runtime_identity).map_err(err)?;

    let wasm_url = runtime_identity["wasm"]["url"]
        .as_str()
        .filter(|u| u.starts_with("/pkg/") && u.ends_with(".wasm"))
        .ok_or_else(|| err("Runtime identity missing valid same-origin wasm.url"))?
        .to_string();
    let expected_sha = runtime_identity["wasm"]["sha256"]
        .as_str()
        .ok_or_else(|| err("Runtime identity missing wasm.sha256"))?
        .to_string();
    let wasm_bytes = bytes(&wasm_url, 64 * 1024 * 1024).await?;
    let verified_sha = verify_wasm_digest_match(&expected_sha, &wasm_bytes).map_err(err)?;
    runtime_identity["wasm"]["verified_sha256"] = json!(verified_sha);
    Ok(runtime_identity)
}

pub(super) struct AdmittedBootGraph {
    pub(super) host: PoetSnapshot,
    pub(super) graph: graph::Graph,
    pub(super) q42_hash: String,
    pub(super) spatial_graph_url: String,
    pub(super) spatial_graph_sha256: String,
    pub(super) spatial_graph_admitted: bool,
    pub(super) settings: Value,
    pub(super) realm_descriptor: Value,
    pub(super) camera: Camera,
}

pub(super) async fn admit_initial_graph(
    canvas: &HtmlCanvasElement,
    source: &str,
) -> Result<AdmittedBootGraph, JsValue> {
    let q42 = bytes("/publication/world.q42", 16 * 1024 * 1024).await?;
    let q42_hash = hash(&q42);
    let mut host = PoetSnapshot::default();
    super::super::knowledge::admit(&mut host, &q42, "publication", "world.q42").map_err(err)?;
    let spatial_graph_url = canvas
        .get_attribute("data-spatial-graph")
        .or_else(|| canvas.get_attribute("data-construct-graph"))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| SPATIAL_GRAPH_VOLUME.to_string());
    let mut spatial_graph_sha256 = String::new();
    let mut spatial_graph_admitted = false;
    if let Ok(cg_bytes) = bytes(&spatial_graph_url, 4 * 1024 * 1024).await {
        spatial_graph_sha256 = hash(&cg_bytes);
        spatial_graph_admitted = super::super::knowledge::admit(
            &mut host,
            &cg_bytes,
            "spatial-graph",
            "spatial-graph.q42",
        )
        .is_ok();
    }
    let graph = graph::from_host(&host).map_err(err)?;
    let settings = policy::evaluate(&mut host, source, "world_settings", &[]).map_err(err)?;
    let realm_descriptor =
        policy::evaluate(&mut host, source, "realm_boot", &[]).unwrap_or_else(|_| Value::Null);
    let camera: Camera = serde_json::from_value(settings["camera"].clone()).map_err(err)?;
    camera.validate().map_err(err)?;
    Ok(AdmittedBootGraph {
        host,
        graph,
        q42_hash,
        spatial_graph_url,
        spatial_graph_sha256,
        spatial_graph_admitted,
        settings,
        realm_descriptor,
        camera,
    })
}

pub(super) struct AdmittedSceneBundle {
    pub(super) scene_url: String,
    pub(super) scene: Scene,
    pub(super) catalog: super::super::catalog::Catalog,
    pub(super) projected: super::super::scene_q42::SceneGraph,
    pub(super) scene_graph_receipt: Value,
    pub(super) water_format: &'static str,
    pub(super) water_regime: String,
    pub(super) water_profile: String,
    pub(super) water_obstacles: usize,
}

pub(super) async fn admit_scene_and_catalog(
    canvas: &HtmlCanvasElement,
    backend: &str,
    requested_backend: &str,
    is_mobile: bool,
    tier_water_quality: u32,
    realm_descriptor: &Value,
    settings: &Value,
    host: &mut PoetSnapshot,
) -> Result<AdmittedSceneBundle, JsValue> {
    let mut scene_url = if let Some(boot_q42) = canvas
        .get_attribute("data-boot-q42")
        .filter(|s| !s.trim().is_empty())
    {
        boot_q42
    } else if (backend == "webgl2" || requested_backend == "webgl2" || is_mobile)
        && canvas.has_attribute("data-scene-mobile")
    {
        canvas.get_attribute("data-scene-mobile").unwrap_or_default()
    } else {
        canvas.get_attribute("data-scene").unwrap_or_default()
    };
    if scene_url.is_empty() {
        scene_url = realm_descriptor["realm_q42"]
            .as_str()
            .or_else(|| settings["realm_q42"].as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(DEFAULT_PUBLIC_REALM_VOLUME)
            .to_string();
    }
    if scene_url.ends_with(".json") {
        return Err(err(
            "JSON scene manifests are retired; point the spatial field runtime at a .q42 realm volume and .vibe boot script",
        ));
    }
    if !scene_url.ends_with(".q42") {
        return Err(err("Unsupported native world realm volume (expected .q42)"));
    }
    let catalog_bytes = bytes("/data/ewm/catalog.q42", 2 * 1024 * 1024).await?;
    super::super::knowledge::admit(host, &catalog_bytes, "catalog", "catalog.q42")
        .map_err(err)?;
    if let Ok(species_bytes) = bytes("/data/ewm/species-catalog.q42", 2 * 1024 * 1024).await {
        let _ = super::super::knowledge::admit(
            host,
            &species_bytes,
            "species-catalog",
            "species-catalog.q42",
        );
    }
    if let Ok(cosmos_bytes) = bytes("/data/ewm/cosmos-catalog.q42", 1024 * 1024).await {
        let _ = super::super::knowledge::admit(
            host,
            &cosmos_bytes,
            "cosmos-catalog",
            "cosmos-catalog.q42",
        );
    }
    let spatial_dir_url = canvas
        .get_attribute("data-spatial-dir")
        .or_else(|| canvas.get_attribute("data-construct-dir"))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "/data/ewm/spatial-directory.q42".to_string());
    if let Ok(spatial_dir_bytes) = bytes(&spatial_dir_url, 512 * 1024).await {
        let _ = super::super::knowledge::admit(
            host,
            &spatial_dir_bytes,
            "spatial-directory",
            "spatial-directory.q42",
        );
    }
    let q42_bytes = bytes(&scene_url, 16 * 1024 * 1024).await?;
    let scene_hash = hash(&q42_bytes);
    super::super::knowledge::admit(host, &q42_bytes, "scene", "scene.q42").map_err(err)?;
    let projected = super::super::scene_q42::from_host(host).map_err(err)?;
    let taxi_park_url = realm_descriptor["taxi_park_q42"].as_str().unwrap_or("");
    if !taxi_park_url.is_empty() {
        if let Ok(taxi_park_bytes) = bytes(taxi_park_url, 1024 * 1024).await {
            let _ = super::super::knowledge::admit(
                host,
                &taxi_park_bytes,
                "taxi-park",
                "taxi-park.q42",
            );
        }
    }
    let catalog = super::super::catalog::Catalog::from_host(host).map_err(err)?;
    let water_raw = bytes(&projected.water_url, 16 * 1024 * 1024).await?;
    if hash(&water_raw) != projected.water_sha256 {
        return Err(err("Water container digest mismatch"));
    }
    let mut scene = projected.scene.clone();
    if !taxi_park_url.is_empty() {
        append_space_camp_enhancement_assets(host, &mut scene);
    }
    // Celestial globes Range in when ScaleRegime leaves LocalEnu (with mathematical cold-boot sphere synthesis).
    // Do not fetch them at woodland boot or package them into wasm.
    let mut parsed_water = super::super::scene_q42::water_from_bytes(&water_raw).map_err(err)?;
    if let Some(ref mut hyd) = parsed_water.hydrology {
        hyd.quality_tier = hyd.quality_tier.min(tier_water_quality);
    }
    let water_format = if water_raw.starts_with(b"QBDL") {
        "hmc"
    } else {
        "10d"
    };
    let water_regime = parsed_water
        .hydrology
        .as_ref()
        .map(|h| h.regime.clone())
        .unwrap_or_else(|| "river".into());
    let water_profile = parsed_water
        .hydrology
        .as_ref()
        .map(|h| h.profile.clone())
        .unwrap_or_else(|| "eucalyptus_blackwater".into());
    let water_obstacles = parsed_water
        .hydrology
        .as_ref()
        .map(|h| h.obstacles_packed.len() / 8)
        .unwrap_or(0);
    let water_emf_bricks = parsed_water
        .hydrology
        .as_ref()
        .map(|h| h.optics_emf_bricks)
        .unwrap_or(0);
    scene.water = Some(parsed_water);
    let scene_graph_receipt = json!({
        "format":"q42",
        "url":scene_url,
        "sha256":scene_hash,
        "reader":"PoetSnapshot::admit_q42_slice",
        "encoding":"q42vol-v4-cbor-ld",
        "engine":"GraphDatabase.sparql",
        "catalog_url":"/data/ewm/catalog.q42",
        "catalog_sha256":hash(&catalog_bytes),
        "gis_terrain":catalog.join.gis_terrain,
        "sparql_hits":catalog.join.sparql_hits,
        "first_paint":catalog.join.first_paint,
        "water_url":projected.water_url,
        "water_sha256":projected.water_sha256,
        "water_format":water_format,
        "water_regime":water_regime,
        "water_profile":water_profile,
        "water_obstacles":water_obstacles,
        "water_emf_bricks":water_emf_bricks,
        "logic_url":projected.logic_url.clone()
    });
    if scene.schema != "webizen.native-world/v1"
        || scene.assets.is_empty()
        || scene.assets.len() > 512
    {
        return Err(err("Unsupported native world artifact manifest"));
    }
    Ok(AdmittedSceneBundle {
        scene_url,
        scene,
        catalog,
        projected,
        scene_graph_receipt,
        water_format,
        water_regime,
        water_profile,
        water_obstacles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_identity_fails_closed_when_signature_missing_or_wasm_digest_mismatches() {
        let missing_sig = json!({ "schema": "webizen.native-runtime-identity/v1" });
        assert!(verify_runtime_identity_envelope(&missing_sig).is_err());

        let null_sig = json!({
            "schema": "webizen.native-runtime-identity/v1",
            "qecp_signature": null
        });
        assert!(verify_runtime_identity_envelope(&null_sig).is_err());

        let payload = b"webizen-wasm-bytes";
        let good_sha = format!("{:x}", Sha256::digest(payload));
        assert_eq!(verify_wasm_digest_match(&good_sha, payload).unwrap(), good_sha);
        assert!(verify_wasm_digest_match("0".repeat(64).as_str(), payload).is_err());
        assert!(verify_wasm_digest_match(&good_sha, b"").is_err());
        assert!(verify_wasm_digest_match("not-a-hex-digest", payload).is_err());
    }
}
