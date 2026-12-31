// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Option B multi-chunk WASM manifest verification, pinned QECP authentication,
//! zero-TOCTOU lazy chunk delegation, and `window.__webizenWasmChunks` telemetry.

use crate::qecp_signatures::{
    canonical_json_bytes, verify_delegated_runtime_identity_envelope,
    verify_pinned_runtime_identity_envelope, QecpDelegationCert, QecpManifestEnvelope,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const MAX_WASM_CHUNK_BYTES: usize = 25 * 1024 * 1024;
const WASM_MAGIC: [u8; 4] = *b"\0asm";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WasmChunkKind {
    Core,
    Gis,
    Worker,
}

impl WasmChunkKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Gis => "gis",
            Self::Worker => "worker",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmChunkEntry {
    pub name: String,
    pub wasm_url: String,
    pub js_url: String,
    pub raw_bytes: usize,
    pub brotli_q11_bytes: Option<usize>,
    pub sha256: String,
    pub js_sha256: String,
    pub load_mode: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmChunkManifest {
    pub schema: String,
    pub boot_core_bytes: usize,
    pub chunks: BTreeMap<String, WasmChunkEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkSizeTelemetry {
    pub raw_bytes: usize,
    pub brotli_q11_bytes: Option<usize>,
    pub wasm_url: String,
    pub js_url: String,
    pub load_mode: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmChunkTelemetry {
    pub schema: String,
    pub loaded_chunks: Vec<String>,
    pub verified_digests: BTreeMap<String, String>,
    pub verified_js_digests: BTreeMap<String, String>,
    pub boot_core_bytes: usize,
    pub chunk_sizes: BTreeMap<String, ChunkSizeTelemetry>,
}

fn validate_sha256_hex(raw: &str, label: &str) -> Result<String, String> {
    let hex = raw.trim().to_ascii_lowercase();
    if hex.len() != 64 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(format!("Invalid 64-hex SHA-256 digest for {label} (fail-closed)"));
    }
    if hex.bytes().all(|b| b == b'0') {
        return Err(format!("All-zero SHA-256 digest forbidden for {label} (fail-closed)"));
    }
    Ok(hex)
}

fn validate_same_origin_pkg_url(url: &str, ext: &str, label: &str) -> Result<String, String> {
    if !url.starts_with("/pkg/") || url.starts_with("//") || url.contains("..") || !url.ends_with(ext) {
        return Err(format!("Invalid same-origin URL '{url}' for {label} (fail-closed)"));
    }
    Ok(url.to_string())
}

/// Verify the QECP (`Ed25519 + ML-DSA-87`) signature covering `runtime-identity.q42.yaml`
/// against the pinned runtime-identity trust anchors. Fails closed on forged/unsigned manifests.
pub fn verify_runtime_identity_qecp(runtime_identity: &Value) -> Result<(), String> {
    if runtime_identity["schema"].as_str() != Some("webizen.native-runtime-identity/v1") {
        return Err("Unsupported runtime-identity schema (fail-closed)".into());
    }
    let sig_val = runtime_identity
        .get("qecp_signature")
        .filter(|v| !v.is_null())
        .ok_or_else(|| "Runtime identity missing required qecp_signature envelope (fail-closed)".to_string())?;
    let envelope: QecpManifestEnvelope = serde_json::from_value(sig_val.clone())
        .map_err(|e| format!("Invalid qecp_signature: {e}"))?;
    let mut unsigned = runtime_identity.clone();
    if let Some(obj) = unsigned.as_object_mut() {
        for key in ["qecp_signature", "qecp_delegation_cert", "@context", "@id", "@type"] {
            obj.remove(key);
        }
    }
    let preimage = canonical_json_bytes(&unsigned)?;
    if let Some(cert_val) = runtime_identity.get("qecp_delegation_cert").filter(|v| !v.is_null()) {
        let cert: QecpDelegationCert = serde_json::from_value(cert_val.clone())
            .map_err(|e| format!("Invalid qecp_delegation_cert: {e}"))?;
        let now_unix = crate::qecp_signatures::current_unix_timestamp_secs()?;
        verify_delegated_runtime_identity_envelope(&envelope, &cert, &preimage, Some(now_unix))
            .map(|_| ())
    } else {
        verify_pinned_runtime_identity_envelope(&envelope, &preimage).map(|_| ())
    }
}

/// Parse and validate `wasm_chunks:` (`core`, `gis`, `worker`, including mandatory `js_sha256`)
/// from a pinned-QECP-verified `runtime-identity.q42.yaml` document.
pub fn parse_wasm_chunk_manifest(runtime_identity: &Value) -> Result<WasmChunkManifest, String> {
    let schema = runtime_identity["schema"]
        .as_str()
        .filter(|s| *s == "webizen.native-runtime-identity/v1")
        .ok_or_else(|| "Unsupported runtime-identity schema".to_string())?
        .to_string();
    let boot_core_bytes = runtime_identity["wasm"]["bytes"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .filter(|&n| n > 0 && n < MAX_WASM_CHUNK_BYTES)
        .ok_or_else(|| "Runtime identity missing valid wasm.bytes".to_string())?;
    let chunks_obj = runtime_identity
        .get("wasm_chunks")
        .and_then(Value::as_object)
        .ok_or_else(|| "Runtime identity missing wasm_chunks manifest section".to_string())?;

    let mut chunks = BTreeMap::new();
    for (name, val) in chunks_obj {
        let obj = val.as_object().ok_or_else(|| format!("wasm_chunks.{name} must be a mapping"))?;
        let wasm_url = validate_same_origin_pkg_url(
            obj.get("wasm_url").and_then(Value::as_str).unwrap_or(""), ".wasm", name,
        )?;
        let js_url = validate_same_origin_pkg_url(
            obj.get("js_url").and_then(Value::as_str).unwrap_or(""), ".js", name,
        )?;
        let raw_bytes = obj.get("raw_bytes").and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n > 0 && n < MAX_WASM_CHUNK_BYTES)
            .ok_or_else(|| format!("wasm_chunks.{name}.raw_bytes out of bounds"))?;
        let brotli_q11_bytes = obj.get("brotli_q11_bytes").and_then(Value::as_u64)
            .and_then(|n| usize::try_from(n).ok());
        let sha256 = validate_sha256_hex(
            obj.get("sha256").and_then(Value::as_str).unwrap_or(""), name,
        )?;
        let js_sha256 = validate_sha256_hex(
            obj.get("js_sha256").and_then(Value::as_str).unwrap_or(""),
            &format!("{name}.js"),
        )?;
        let load_mode = obj.get("load_mode").and_then(Value::as_str)
            .unwrap_or("lazy-on-demand").to_string();
        chunks.insert(name.clone(), WasmChunkEntry {
            name: name.clone(), wasm_url, js_url, raw_bytes, brotli_q11_bytes,
            sha256, js_sha256, load_mode,
        });
    }
    for required in ["core", "gis", "worker"] {
        if !chunks.contains_key(required) {
            return Err(format!("Signed wasm_chunks manifest missing required chunk '{required}'"));
        }
    }
    Ok(WasmChunkManifest { schema, boot_core_bytes, chunks })
}

/// Fail-closed verification of downloaded WASM chunk bytes before instantiation.
pub fn verify_chunk_bytes(entry: &WasmChunkEntry, bytes: &[u8]) -> Result<String, String> {
    if bytes.len() < 8 || bytes[..4] != WASM_MAGIC {
        return Err(format!("Chunk '{}' lacks valid WebAssembly magic header", entry.name));
    }
    if bytes.len() >= MAX_WASM_CHUNK_BYTES {
        return Err(format!("Chunk '{}' ({} B) exceeds < 25 MiB static cap", entry.name, bytes.len()));
    }
    if bytes.len() != entry.raw_bytes {
        return Err(format!("Chunk '{}' length mismatch ({} != {})", entry.name, bytes.len(), entry.raw_bytes));
    }
    let expected = validate_sha256_hex(&entry.sha256, &entry.name)?;
    let actual = format!("{:x}", Sha256::digest(bytes));
    if actual != expected {
        return Err(format!("Chunk '{}' SHA-256 mismatch (expected {expected}, got {actual})", entry.name));
    }
    Ok(actual)
}

#[derive(Clone, Debug, Default)]
pub struct ChunkRegistry {
    manifest: Option<WasmChunkManifest>,
    telemetry: WasmChunkTelemetry,
}

impl ChunkRegistry {
    pub fn apply_manifest(&mut self, manifest: WasmChunkManifest) {
        self.telemetry.schema = manifest.schema.clone();
        self.telemetry.boot_core_bytes = manifest.boot_core_bytes;
        self.telemetry.chunk_sizes.clear();
        for (name, entry) in &manifest.chunks {
            self.telemetry.chunk_sizes.insert(name.clone(), ChunkSizeTelemetry {
                raw_bytes: entry.raw_bytes, brotli_q11_bytes: entry.brotli_q11_bytes,
                wasm_url: entry.wasm_url.clone(), js_url: entry.js_url.clone(),
                load_mode: entry.load_mode.clone(),
            });
        }
        self.manifest = Some(manifest);
    }

    pub fn entry(&self, kind: WasmChunkKind) -> Option<&WasmChunkEntry> {
        self.manifest.as_ref().and_then(|m| m.chunks.get(kind.as_str()))
    }

    pub fn mark_loaded(&mut self, kind: WasmChunkKind, verified_sha256: String, verified_js_sha256: Option<String>) {
        let key = kind.as_str().to_string();
        if !self.telemetry.loaded_chunks.contains(&key) {
            self.telemetry.loaded_chunks.push(key.clone());
        }
        self.telemetry.verified_digests.insert(key.clone(), verified_sha256);
        if let Some(js_sha) = verified_js_sha256 {
            self.telemetry.verified_js_digests.insert(key, js_sha);
        }
    }

    pub fn telemetry(&self) -> &WasmChunkTelemetry { &self.telemetry }
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
mod wasm_bridge {
    use super::*;
    use std::cell::RefCell;
    use wasm_bindgen::{prelude::*, JsCast};
    use wasm_bindgen_futures::JsFuture;

    thread_local! {
        static REGISTRY: RefCell<ChunkRegistry> = RefCell::new(ChunkRegistry::default());
        static MODULES: RefCell<BTreeMap<String, JsValue>> = const { RefCell::new(BTreeMap::new()) };
    }

    fn err_js(msg: impl ToString) -> JsValue { JsValue::from_str(&msg.to_string()) }

    fn publish_telemetry_to_window(telemetry: &WasmChunkTelemetry) {
        let Some(win) = web_sys::window() else { return; };
        let key = JsValue::from_str("__webizenWasmChunks");
        if let Ok(existing) = js_sys::Reflect::get(&win, &key) {
            if existing.is_object() && !existing.is_null() {
                if let Ok(reg_fn) = js_sys::Reflect::get(&existing, &JsValue::from_str("registerVerifiedChunk")) {
                    if let Some(func) = reg_fn.dyn_ref::<js_sys::Function>() {
                        for (name, sha) in &telemetry.verified_digests {
                            let sz = telemetry.chunk_sizes.get(name);
                            let raw_b = sz.map(|s| s.raw_bytes as f64).unwrap_or(0.0);
                            let br_b = sz.and_then(|s| s.brotli_q11_bytes)
                                .map(|b| JsValue::from_f64(b as f64)).unwrap_or(JsValue::NULL);
                            let args = js_sys::Array::of4(
                                &JsValue::from_str(name), &JsValue::from_str(sha),
                                &JsValue::from_f64(raw_b), &br_b,
                            );
                            let _ = func.apply(&existing, &args);
                        }
                        return;
                    }
                }
            }
        }
        if let Ok(parsed) = serde_json::to_string(telemetry).ok().and_then(|s| js_sys::JSON::parse(&s).ok()).ok_or(()) {
            let _ = js_sys::Reflect::set(&win, &key, &parsed);
        }
    }

    /// Admit a QECP-pinned `runtime-identity.q42.yaml` at boot (records manifest metadata only;
    /// `"core"` is published to `window.__webizenWasmChunks` only after digest verification succeeds).
    pub(crate) fn admit_verified_runtime_identity(runtime_identity: &Value) -> Result<WasmChunkManifest, String> {
        verify_runtime_identity_qecp(runtime_identity)?;
        let manifest = parse_wasm_chunk_manifest(runtime_identity)?;
        REGISTRY.with(|reg| {
            reg.borrow_mut().apply_manifest(manifest.clone());
        });
        Ok(manifest)
    }

    /// Publish `"core"` as verified to `window.__webizenWasmChunks` AFTER either pre-instantiation
    /// or fallback `verify_chunk_bytes` verification succeeds.
    pub(crate) fn record_core_chunk_verified(verified_sha: &str, verified_js_sha: &str) {
        let telemetry = REGISTRY.with(|reg| {
            let mut r = reg.borrow_mut();
            r.mark_loaded(
                WasmChunkKind::Core,
                verified_sha.to_ascii_lowercase(),
                Some(verified_js_sha.to_ascii_lowercase()),
            );
            r.telemetry().clone()
        });
        publish_telemetry_to_window(&telemetry);
    }

    /// Returns `true` when `site/world/wasm-chunks.js` (`bootVerifiedCore`) already verified
    /// `webizen_world_bg.wasm` + `webizen_world.js` BEFORE instantiation with matching digests.
    pub(crate) fn core_preverified_by_chunk_loader(expected_sha: &str, expected_js_sha: &str, expected_bytes: usize) -> bool {
        let Some(win) = web_sys::window() else { return false; };
        let Ok(bridge) = js_sys::Reflect::get(&win, &"__webizenWasmChunks".into()) else { return false; };
        if !bridge.is_object() || bridge.is_null() { return false; }
        let qecp_ok = js_sys::Reflect::get(&bridge, &"qecp_ed25519_verified".into())
            .ok().and_then(|v| v.as_bool()).unwrap_or(false);
        let core_bytes = js_sys::Reflect::get(&bridge, &"boot_core_bytes".into())
            .ok().and_then(|v| v.as_f64()).map(|n| n as usize).unwrap_or(0);
        let core_sha = js_sys::Reflect::get(&bridge, &"verified_digests".into())
            .ok().and_then(|obj| js_sys::Reflect::get(&obj, &"core".into()).ok())
            .and_then(|v| v.as_string()).unwrap_or_default();
        let core_js_sha = js_sys::Reflect::get(&bridge, &"verified_js_digests".into())
            .ok().and_then(|obj| js_sys::Reflect::get(&obj, &"core".into()).ok())
            .and_then(|v| v.as_string()).unwrap_or_default();
        qecp_ok
            && core_bytes == expected_bytes
            && core_sha.eq_ignore_ascii_case(expected_sha)
            && core_js_sha.eq_ignore_ascii_case(expected_js_sha)
    }

    /// Record a worker-verified `webizen_worker_bg.wasm` digest reported by `asset-worker.js`.
    pub(crate) fn record_worker_chunk_verified(verified_sha: &str) {
        let expected_ok = REGISTRY.with(|reg| {
            let mut r = reg.borrow_mut();
            let entry_matches = r.entry(WasmChunkKind::Worker)
                .is_some_and(|e| e.sha256.eq_ignore_ascii_case(verified_sha));
            if entry_matches {
                let js_sha = r.entry(WasmChunkKind::Worker).map(|e| e.js_sha256.clone());
                r.mark_loaded(WasmChunkKind::Worker, verified_sha.to_ascii_lowercase(), js_sha);
                Some(r.telemetry().clone())
            } else {
                None
            }
        });
        if let Some(telemetry) = expected_ok {
            publish_telemetry_to_window(&telemetry);
        }
    }

    /// Lazily load a verified chunk (`WasmChunkKind::Gis` or `WasmChunkKind::Worker`) via the
    /// single-fetch, zero-TOCTOU `window.__webizenWasmChunks.loadChunk(key)` bridge and assert
    /// its reported WASM + JS SHA-256 digests match the pinned Rust manifest.
    pub(crate) async fn ensure_chunk_loaded(kind: WasmChunkKind) -> Result<JsValue, JsValue> {
        let key = kind.as_str().to_string();
        if let Some(cached) = MODULES.with(|m| m.borrow().get(&key).cloned()) {
            return Ok(cached);
        }
        let entry = REGISTRY
            .with(|reg| reg.borrow().entry(kind).cloned())
            .ok_or_else(|| err_js(format!("Chunk manifest not admitted before loading '{key}'")))?;

        let win = web_sys::window().ok_or_else(|| err_js("No window for lazy WASM chunk loader"))?;
        let bridge = js_sys::Reflect::get(&win, &"__webizenWasmChunks".into())?;
        if !bridge.is_object() || bridge.is_null() {
            return Err(err_js("window.__webizenWasmChunks bridge unavailable (fail-closed)"));
        }
        let load_fn = js_sys::Reflect::get(&bridge, &"loadChunk".into())?
            .dyn_into::<js_sys::Function>()
            .map_err(|_| err_js("window.__webizenWasmChunks.loadChunk missing (fail-closed)"))?;
        let promise = load_fn
            .call1(&bridge, &JsValue::from_str(&key))?
            .dyn_into::<js_sys::Promise>()
            .map_err(|_| err_js("loadChunk did not return a Promise"))?;
        let handle = JsFuture::from(promise).await?;

        let verified_wasm = js_sys::Reflect::get(&bridge, &"verified_digests".into())
            .ok().and_then(|o| js_sys::Reflect::get(&o, &JsValue::from_str(&key)).ok())
            .and_then(|v| v.as_string()).unwrap_or_default();
        let verified_js = js_sys::Reflect::get(&bridge, &"verified_js_digests".into())
            .ok().and_then(|o| js_sys::Reflect::get(&o, &JsValue::from_str(&key)).ok())
            .and_then(|v| v.as_string()).unwrap_or_default();
        if !verified_wasm.eq_ignore_ascii_case(&entry.sha256)
            || !verified_js.eq_ignore_ascii_case(&entry.js_sha256)
        {
            return Err(err_js(format!(
                "Chunk '{key}' verified digests mismatch pinned Rust manifest (fail-closed)"
            )));
        }

        let telemetry = REGISTRY.with(|reg| {
            let mut r = reg.borrow_mut();
            r.mark_loaded(kind, entry.sha256.clone(), Some(entry.js_sha256.clone()));
            r.telemetry().clone()
        });
        publish_telemetry_to_window(&telemetry);
        MODULES.with(|m| { m.borrow_mut().insert(key, handle.clone()); });
        Ok(handle)
    }
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub(crate) use wasm_bridge::{
    admit_verified_runtime_identity, core_preverified_by_chunk_loader, ensure_chunk_loaded,
    record_core_chunk_verified, record_worker_chunk_verified,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qecp_signatures::{QecpSignatureAlg, QecpSigningKeypair, QECP_CTX_RUNTIME_IDENTITY};
    use serde_json::json;

    fn sample_identity(gis_bytes: &[u8]) -> Value {
        let gis_sha = format!("{:x}", Sha256::digest(gis_bytes));
        json!({
            "schema": "webizen.native-runtime-identity/v1",
            "wasm": { "url": "/pkg/native-world/webizen_world_bg.wasm", "bytes": 8_000_000, "sha256": "1".repeat(64) },
            "wasm_chunks": {
                "core": { "wasm_url": "/pkg/native-world/webizen_world_bg.wasm", "js_url": "/pkg/native-world/webizen_world.js", "raw_bytes": 8_000_000, "brotli_q11_bytes": 2_400_000, "sha256": "1".repeat(64), "js_sha256": "a".repeat(64), "load_mode": "eager-boot" },
                "gis": { "wasm_url": "/pkg/native-world/webizen_gis_bg.wasm", "js_url": "/pkg/native-world/webizen_gis.js", "raw_bytes": gis_bytes.len(), "brotli_q11_bytes": 120_000, "sha256": gis_sha, "js_sha256": "b".repeat(64), "load_mode": "lazy-on-demand" },
                "worker": { "wasm_url": "/pkg/native-world/webizen_worker_bg.wasm", "js_url": "/pkg/native-world/webizen_worker.js", "raw_bytes": 180_000, "brotli_q11_bytes": 65_000, "sha256": "2".repeat(64), "js_sha256": "c".repeat(64), "load_mode": "lazy-worker" }
            }
        })
    }

    #[test]
    fn parses_manifest_and_verifies_chunk_bytes_fail_closed() {
        let valid_wasm = b"\0asm\x01\x00\x00\x00";
        let manifest = parse_wasm_chunk_manifest(&sample_identity(valid_wasm)).expect("manifest");
        let core = manifest.chunks.get("core").expect("core chunk").clone();
        let gis = manifest.chunks.get("gis").expect("gis chunk").clone();
        let sha = verify_chunk_bytes(&gis, valid_wasm).expect("valid wasm bytes verify");
        assert_eq!(sha, gis.sha256);
        assert!(verify_chunk_bytes(&gis, b"\0asm\x01\x00\x00\x01").is_err());
        assert!(verify_chunk_bytes(&gis, b"NOPE\x01\x00\x00\x00").is_err());

        let mut reg = ChunkRegistry::default();
        reg.apply_manifest(manifest);
        assert!(reg.telemetry().loaded_chunks.is_empty());
        reg.mark_loaded(WasmChunkKind::Core, core.sha256.clone(), Some(core.js_sha256.clone()));
        assert_eq!(reg.telemetry().loaded_chunks, vec!["core".to_string()]);
        reg.mark_loaded(WasmChunkKind::Gis, sha, Some(gis.js_sha256));
        assert_eq!(reg.telemetry().loaded_chunks, vec!["core".to_string(), "gis".to_string()]);
    }

    #[test]
    fn rejects_attacker_self_signed_missing_js_sha_and_bad_urls() {
        let mut doc = sample_identity(b"\0asm\x01\x00\x00\x00");
        assert!(verify_runtime_identity_qecp(&doc).is_err());

        // Self-signed by an attacker keypair MUST fail pinned-key authentication
        let preimage = canonical_json_bytes(&doc).unwrap();
        let attacker = QecpSigningKeypair::from_domain_label(
            QecpSignatureAlg::Ed25519MlDsa87,
            "did:attacker:fake-build",
        )
        .unwrap();
        let forged_env = attacker
            .sign_manifest_envelope("did:webizen:build:runtime-identity-v1", QECP_CTX_RUNTIME_IDENTITY, &preimage)
            .unwrap();
        let mut forged_doc = doc.clone();
        forged_doc["qecp_signature"] = serde_json::to_value(forged_env).unwrap();
        assert!(verify_runtime_identity_qecp(&forged_doc).is_err());

        // Missing js_sha256 MUST fail closed
        let mut no_js_sha = doc.clone();
        no_js_sha["wasm_chunks"]["gis"]["js_sha256"] = json!("");
        assert!(parse_wasm_chunk_manifest(&no_js_sha).is_err());

        doc["wasm_chunks"]["gis"]["wasm_url"] = json!("https://evil.example/gis.wasm");
        assert!(parse_wasm_chunk_manifest(&doc).is_err());
    }
}
