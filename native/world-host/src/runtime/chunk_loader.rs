// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Option B multi-chunk WASM manifest verification, lazy on-demand loader, and
//! `window.__webizenWasmChunks` telemetry bridge for `webizen-world-host`.

#![allow(dead_code)]

use crate::qecp_signatures::{
    canonical_json_bytes, verify_manifest_envelope, QecpManifestEnvelope,
    QECP_CTX_RUNTIME_IDENTITY,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const MAX_WASM_CHUNK_BYTES: usize = 25 * 1024 * 1024;
pub const RUNTIME_IDENTITY_PATH: &str = "/pkg/native-world/runtime-identity.q42.yaml";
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
        match self { Self::Core => "core", Self::Gis => "gis", Self::Worker => "worker" }
    }
    pub fn parse(name: &str) -> Result<Self, String> {
        match name.trim().to_ascii_lowercase().as_str() {
            "core" => Ok(Self::Core),
            "gis" => Ok(Self::Gis),
            "worker" => Ok(Self::Worker),
            other => Err(format!("Unknown WASM chunk '{other}'")),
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
    pub js_sha256: Option<String>,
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
    pub loaded_chunks: Vec<String>,
    pub verified_digests: BTreeMap<String, String>,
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

/// Verify the QECP (`Ed25519 + ML-DSA-87`) signature covering `runtime-identity.q42.yaml`.
pub fn verify_runtime_identity_qecp(runtime_identity: &Value) -> Result<(), String> {
    if runtime_identity["schema"].as_str() != Some("webizen.native-runtime-identity/v1") {
        return Err("Unsupported runtime-identity schema (fail-closed)".into());
    }
    let sig_val = runtime_identity
        .get("qecp_signature")
        .filter(|v| !v.is_null())
        .ok_or_else(|| "Runtime identity missing required qecp_signature envelope".to_string())?;
    let envelope: QecpManifestEnvelope = serde_json::from_value(sig_val.clone())
        .map_err(|e| format!("Invalid qecp_signature: {e}"))?;
    let mut unsigned = runtime_identity.clone();
    if let Some(obj) = unsigned.as_object_mut() {
        for key in ["qecp_signature", "@context", "@id", "@type"] {
            obj.remove(key);
        }
    }
    let preimage = canonical_json_bytes(&unsigned)?;
    verify_manifest_envelope(&envelope, QECP_CTX_RUNTIME_IDENTITY, &preimage).map(|_| ())
}

/// Parse and validate `wasm_chunks:` from a verified `runtime-identity.q42.yaml` JSON value.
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
        let js_sha256 = match obj.get("js_sha256").and_then(Value::as_str) {
            Some(s) if !s.trim().is_empty() => Some(validate_sha256_hex(s, &format!("{name}.js"))?),
            _ => None,
        };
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

/// Fail-closed verification of downloaded WASM chunk bytes before compilation.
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
        self.telemetry.boot_core_bytes = manifest.boot_core_bytes;
        if !self.telemetry.loaded_chunks.iter().any(|c| c == "core") {
            self.telemetry.loaded_chunks.push("core".to_string());
        }
        if let Some(core) = manifest.chunks.get("core") {
            self.telemetry.verified_digests.insert("core".to_string(), core.sha256.clone());
        }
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

    pub fn mark_loaded(&mut self, kind: WasmChunkKind, verified_sha256: String) {
        let key = kind.as_str().to_string();
        if !self.telemetry.loaded_chunks.contains(&key) {
            self.telemetry.loaded_chunks.push(key.clone());
        }
        self.telemetry.verified_digests.insert(key, verified_sha256);
    }

    pub fn telemetry(&self) -> &WasmChunkTelemetry { &self.telemetry }
    pub fn telemetry_json(&self) -> Value { json!(self.telemetry) }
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

    async fn webcrypto_sha256_hex(bytes: &[u8]) -> Result<String, JsValue> {
        let win = web_sys::window().ok_or_else(|| err_js("No window for WebCrypto SHA-256"))?;
        let subtle = js_sys::Reflect::get(&js_sys::Reflect::get(&win, &"crypto".into())?, &"subtle".into())?;
        let digest_fn = js_sys::Reflect::get(&subtle, &"digest".into())?
            .dyn_into::<js_sys::Function>()
            .map_err(|_| err_js("crypto.subtle.digest unavailable (fail-closed)"))?;
        let u8_arr = js_sys::Uint8Array::from(bytes);
        let promise = digest_fn.call2(&subtle, &"SHA-256".into(), &u8_arr)?
            .dyn_into::<js_sys::Promise>()
            .map_err(|_| err_js("crypto.subtle.digest did not return Promise"))?;
        let ab = JsFuture::from(promise).await?;
        let mut hex = String::with_capacity(64);
        for b in js_sys::Uint8Array::new(&ab).to_vec() {
            use std::fmt::Write as _;
            let _ = write!(&mut hex, "{b:02x}");
        }
        Ok(hex)
    }

    pub async fn load_signed_chunk_manifest() -> Result<WasmChunkManifest, JsValue> {
        let doc = super::super::yaml_ld_file(RUNTIME_IDENTITY_PATH, 512 * 1024).await?;
        verify_runtime_identity_qecp(&doc).map_err(err_js)?;
        let manifest = parse_wasm_chunk_manifest(&doc).map_err(err_js)?;
        let telemetry = REGISTRY.with(|reg| {
            let mut r = reg.borrow_mut();
            r.apply_manifest(manifest.clone());
            r.telemetry().clone()
        });
        publish_telemetry_to_window(&telemetry);
        Ok(manifest)
    }

    pub async fn ensure_chunk_loaded(kind: WasmChunkKind) -> Result<JsValue, JsValue> {
        let key = kind.as_str().to_string();
        if let Some(cached) = MODULES.with(|m| m.borrow().get(&key).cloned()) {
            return Ok(cached);
        }
        let entry = match REGISTRY.with(|reg| reg.borrow().entry(kind).cloned()) {
            Some(e) => e,
            None => load_signed_chunk_manifest().await?.chunks.get(&key).cloned()
                .ok_or_else(|| err_js(format!("Missing chunk '{key}' in signed manifest")))?,
        };
        let raw_bytes = super::super::bytes(&entry.wasm_url, MAX_WASM_CHUNK_BYTES).await?;
        let rust_sha = verify_chunk_bytes(&entry, &raw_bytes).map_err(err_js)?;
        let subtle_sha = webcrypto_sha256_hex(&raw_bytes).await?;
        if subtle_sha != rust_sha {
            return Err(err_js(format!("Chunk '{key}' WebCrypto SHA-256 mismatch ({subtle_sha})")));
        }
        let handle = compile_or_delegate(&key, &raw_bytes).await?;
        let telemetry = REGISTRY.with(|reg| {
            let mut r = reg.borrow_mut();
            r.mark_loaded(kind, rust_sha);
            r.telemetry().clone()
        });
        publish_telemetry_to_window(&telemetry);
        MODULES.with(|m| { m.borrow_mut().insert(key, handle.clone()); });
        Ok(handle)
    }

    async fn compile_or_delegate(key: &str, raw_bytes: &[u8]) -> Result<JsValue, JsValue> {
        if let Some(win) = web_sys::window() {
            if let Ok(bridge) = js_sys::Reflect::get(&win, &"__webizenWasmChunks".into()) {
                if let Ok(load_fn) = js_sys::Reflect::get(&bridge, &"loadChunk".into()) {
                    if let Some(func) = load_fn.dyn_ref::<js_sys::Function>() {
                        let p = func.call1(&bridge, &JsValue::from_str(key))?.dyn_into::<js_sys::Promise>()?;
                        return JsFuture::from(p).await;
                    }
                }
            }
        }
        let buf = js_sys::Uint8Array::from(raw_bytes);
        JsFuture::from(js_sys::WebAssembly::compile(&buf)).await
    }

    pub fn current_chunk_telemetry() -> WasmChunkTelemetry {
        REGISTRY.with(|reg| reg.borrow().telemetry().clone())
    }
}

#[cfg(all(target_arch = "wasm32", feature = "qualia-runtime"))]
pub use wasm_bridge::{current_chunk_telemetry, ensure_chunk_loaded, load_signed_chunk_manifest};

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_identity(gis_bytes: &[u8]) -> Value {
        let gis_sha = format!("{:x}", Sha256::digest(gis_bytes));
        json!({
            "schema": "webizen.native-runtime-identity/v1",
            "wasm": { "url": "/pkg/native-world/webizen_world_bg.wasm", "bytes": 8_000_000, "sha256": "1".repeat(64) },
            "wasm_chunks": {
                "core": { "wasm_url": "/pkg/native-world/webizen_world_bg.wasm", "js_url": "/pkg/native-world/webizen_world.js", "raw_bytes": 8_000_000, "brotli_q11_bytes": 2_400_000, "sha256": "1".repeat(64), "load_mode": "eager-boot" },
                "gis": { "wasm_url": "/pkg/native-world/webizen_gis_bg.wasm", "js_url": "/pkg/native-world/webizen_gis.js", "raw_bytes": gis_bytes.len(), "brotli_q11_bytes": 120_000, "sha256": gis_sha, "load_mode": "lazy-on-demand" },
                "worker": { "wasm_url": "/pkg/native-world/webizen_worker_bg.wasm", "js_url": "/pkg/native-world/webizen_worker.js", "raw_bytes": 180_000, "brotli_q11_bytes": 65_000, "sha256": "2".repeat(64), "load_mode": "lazy-worker" }
            }
        })
    }

    #[test]
    fn parses_manifest_and_verifies_chunk_bytes_fail_closed() {
        let valid_wasm = b"\0asm\x01\x00\x00\x00";
        let manifest = parse_wasm_chunk_manifest(&sample_identity(valid_wasm)).expect("manifest");
        let gis = manifest.chunks.get("gis").expect("gis chunk");
        let sha = verify_chunk_bytes(gis, valid_wasm).expect("valid wasm bytes verify");
        assert_eq!(sha, gis.sha256);
        assert!(verify_chunk_bytes(gis, b"\0asm\x01\x00\x00\x01").is_err());
        assert!(verify_chunk_bytes(gis, b"NOPE\x01\x00\x00\x00").is_err());

        let mut reg = ChunkRegistry::default();
        reg.apply_manifest(manifest);
        assert_eq!(reg.telemetry().loaded_chunks, vec!["core".to_string()]);
        reg.mark_loaded(WasmChunkKind::Gis, sha);
        assert_eq!(reg.telemetry().loaded_chunks, vec!["core".to_string(), "gis".to_string()]);
    }

    #[test]
    fn rejects_missing_qecp_signature_and_bad_urls() {
        let mut doc = sample_identity(b"\0asm\x01\x00\x00\x00");
        assert!(verify_runtime_identity_qecp(&doc).is_err());
        doc["wasm_chunks"]["gis"]["wasm_url"] = json!("https://evil.example/gis.wasm");
        assert!(parse_wasm_chunk_manifest(&doc).is_err());
    }
}
