// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Lazy-loaded Webizen Worker WASM chunk (`webizen_worker_bg.wasm`).
//!
//! Designed to execute inside `WorkerGlobalScope` (or lazy main-thread fallback)
//! for heavy `.10d`, `.hmc`, and KTX2 inspection and fail-closed SHA-256 verification.

#![forbid(unsafe_code)]

pub mod decode;
pub mod ranged;

#[cfg(test)]
mod tests;

pub use decode::{
    crc32c, crc32c_update, inspect_ktx2_impl, sha256_hex, verify_and_inspect_10d_impl,
    verify_and_inspect_hmc_impl, verify_sha256_fail_closed, worker_chunk_info_data,
    HmcEntrySummary, HmcInspection, HoloPhaseSummary, Ktx2Inspection, Ktx2LevelSummary,
    MaterialSummary, MeshSummary, SectionSummary, TenDInspection, WorkerChunkInfo,
    FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE, MAGIC_10D, MAGIC_HOLO, MAGIC_KTX2, MAGIC_MID2, MAGIC_QBDL,
};
pub use ranged::{verify_and_inspect_ranged_slice_impl, RangedSliceInspection};

#[cfg(target_arch = "wasm32")]
mod wasm_api {
    use super::decode;
    use serde::Serialize;
    use wasm_bindgen::prelude::*;

    fn to_js_value<T: Serialize>(value: &T) -> Result<JsValue, JsValue> {
        let json = serde_json::to_string(value)
            .map_err(|e| JsValue::from_str(&format!("Worker chunk serialization error: {e}")))?;
        js_sys::JSON::parse(&json)
    }

    /// Verify SHA-256 fail-closed and inspect `.10d` header, sections, `HOLO 0x0306`, mesh, and materials.
    #[wasm_bindgen]
    pub fn verify_and_inspect_10d(raw: &[u8], expected_sha256: &str) -> Result<JsValue, JsValue> {
        let res = decode::verify_and_inspect_10d_impl(raw, expected_sha256)
            .map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Verify SHA-256 fail-closed and validate `.hmc` (`QBDL`) manifest, CRC-32C, and per-entry digests.
    #[wasm_bindgen]
    pub fn verify_and_inspect_hmc(raw: &[u8], expected_sha256: &str) -> Result<JsValue, JsValue> {
        let res = decode::verify_and_inspect_hmc_impl(raw, expected_sha256)
            .map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Verify SHA-256 fail-closed and validate bounds & header invariants for an HTTP `206` ranged slice.
    #[wasm_bindgen]
    pub fn verify_and_inspect_ranged_slice(
        slice: &[u8],
        expected_sha256: &str,
        range_start: u64,
        range_end: u64,
        total_length: u64,
    ) -> Result<JsValue, JsValue> {
        let res = super::ranged::verify_and_inspect_ranged_slice_impl(
            slice,
            expected_sha256,
            range_start,
            range_end,
            total_length,
        )
        .map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Inspect a KTX 2.0 header, supercompression scheme, and mip level index.
    #[wasm_bindgen]
    pub fn inspect_ktx2(raw: &[u8]) -> Result<JsValue, JsValue> {
        let res = decode::inspect_ktx2_impl(raw).map_err(|e| JsValue::from_str(&e))?;
        to_js_value(&res)
    }

    /// Return static capability metadata for `webizen_worker_bg.wasm`.
    #[wasm_bindgen]
    pub fn worker_chunk_info() -> JsValue {
        to_js_value(&decode::worker_chunk_info_data()).unwrap_or(JsValue::NULL)
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm_api::{
    inspect_ktx2, verify_and_inspect_10d, verify_and_inspect_hmc,
    verify_and_inspect_ranged_slice, worker_chunk_info,
};
