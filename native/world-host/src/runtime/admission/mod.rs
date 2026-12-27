// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Asset URL allowlist resolution, SHA-256 verification, container magic checks, and QECP admission.

mod url;
mod verify;

#[cfg(test)]
mod tests;

#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub use url::parse_allowlist_json;
pub use url::{
    default_allowlist, is_allowed_asset_url, is_valid_sha256_hex,
    normalize_qualia_or_http_logical_url, resolve_asset_candidates,
};
#[cfg(not(target_arch = "wasm32"))]
pub use url::DEFAULT_ALLOWED_ORIGINS;
#[cfg(all(not(test), target_arch = "wasm32", feature = "qualia-runtime"))]
pub(crate) use verify::check;
#[cfg(all(not(test), not(target_arch = "wasm32"), feature = "qualia-runtime"))]
pub(crate) use verify::admit_verified_bytes;
pub use verify::{
    check_magic, format_from_path, AssetFormat, MAGIC_10D_BYTES, MAGIC_E64_BYTES, MAGIC_EMF_BYTES,
    MAGIC_M64_BYTES, MAGIC_Q42_PREFIX, MAGIC_QAC_BYTES,
};
#[cfg(not(target_arch = "wasm32"))]
pub use verify::{
    build_asset_qecp_payload, sha256_hex, sign_qecp_asset_admission, verify_qecp_asset_admission,
    verify_sha256_and_magic,
};
