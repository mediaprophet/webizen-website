//! HTTP Byte-Range `.hmc` (`QBDL`) Progressive Streamer (`HmcZoneLoader`),
//! Selective Entry Extraction (`LoadedHmcPackage`), and Zone / Spatial Directory Parsers.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Streams only the 64-byte `QBDL` header, the CBOR index footer, compact `.q42` / `.vibe`
//! payloads, non-`-pbr.10d` meshes (with `-pbr.10d` fallback), and bounded `.emf` headers or
//! zone fields over HTTP `206 Partial Content` (with safe `HTTP 200` fallback), verifying
//! every full ranged entry against its 32-byte `BundleEntry::sha256` before admission.

#![allow(dead_code)]

mod directory_probe;
#[cfg(target_arch = "wasm32")]
mod entity_mount;
#[cfg(target_arch = "wasm32")]
mod http_streamer;
mod policy;
mod range_planner;
mod spatial_directory;
mod types;
mod zone_q42;
#[cfg(target_arch = "wasm32")]
mod zone_streamer;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_zone;

pub const MAX_HMC_INDEX_BYTES: usize = 512 * 1024;
pub const MAX_Q42_ENTRY_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_VIBE_ENTRY_BYTES: usize = 512 * 1024;
pub const MAX_10D_ENTRY_BYTES: usize = 24 * 1024 * 1024;
pub const MAX_FULL_EMF_ENTRY_BYTES: usize = 6 * 1024 * 1024;
pub const EMF_HEADER_PREFIX_BYTES: u64 = 256;
pub const MAX_UNRANGED_HTTP200_FALLBACK_BYTES: u64 = 2 * 1024 * 1024;
pub const DEFAULT_INLINE_EPSILON_RELATIVE: f64 = 78.4;
pub const DEFAULT_INLINE_CONDUCTIVITY_S_PER_M: f64 = 0.012;

#[cfg(target_arch = "wasm32")]
pub use http_streamer::fetch_byte_range;
#[cfg(target_arch = "wasm32")]
pub(super) use http_streamer::fetch_hmc_single_entry_10d;
pub use policy::cached_hmc_package;
#[cfg(target_arch = "wasm32")]
pub(super) use zone_streamer::spawn_community_grounds_hmc_streamer;
