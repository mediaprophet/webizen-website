//! Subject-aware clinical anatomy atlas helpers and cartridge-backed SHA-256 / origin lookup.
//!
//! All 13 clinical `.10d` organ SHA-256 digests live in
//! `data/ewm/cartridges/clinical-anatomy.cartridge.q42.yaml` (zero hardcoded digests here).
//! The Cotter catchment origin coordinates live in
//! `data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml`; the constants below serve only
//! as fallback defaults when no cartridge origin is mounted.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::cell::RefCell;
use std::collections::BTreeMap;

/// Fallback WGS84 latitude used only when `cartridge_origin_wgs84()` returns `None`.
/// Primary source: `data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml`.
pub(super) const CATCHMENT_ORIGIN_LAT_DEG: f64 = -35.29;
/// Fallback WGS84 longitude used only when `cartridge_origin_wgs84()` returns `None`.
/// Primary source: `data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml`.
pub(super) const CATCHMENT_ORIGIN_LON_DEG: f64 = 149.07;
/// Fallback WGS84 altitude (m) used only when `cartridge_origin_wgs84()` returns `None`.
/// Primary source: `data/ewm/cartridges/cotter-field-study.cartridge.q42.yaml`.
pub(super) const CATCHMENT_ORIGIN_ALT_M: f64 = 541.0;

pub(super) const EXPLORER_TIM_SUBJECT_ID: &str = "explorer-tim";
pub(super) const EXPLORER_TIM_SUBJECT_LABEL: &str = "Tim · Homo sapiens (Adult Male XY)";
pub(super) const HUMANCENTRICHEALTH_RAW_BASE: &str =
    "https://raw.githubusercontent.com/humancentrichealth";

thread_local! {
    /// Mounted cartridge asset SHA-256 pin table populated from `webizen_cartridge::CartridgeAssetRegistry`.
    /// Empty when no cartridge is mounted (`clinical_expected_sha256` returns `""`).
    static CARTRIDGE_PIN_MAP: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) };
    /// Optional WGS84 `[lat_deg, lon_deg, alt_m]` origin supplied by the active mounted cartridge deck.
    static CARTRIDGE_ORIGIN_WGS84: RefCell<Option<[f64; 3]>> = const { RefCell::new(None) };
}

/// Install or replace the active cartridge asset SHA-256 pin table.
/// Coordinator hook: populate from `registry.assets()` when mounting/ejecting a cartridge deck.
#[allow(dead_code)]
pub(crate) fn set_cartridge_pin_map(pins: BTreeMap<String, String>) {
    CARTRIDGE_PIN_MAP.with(|m| {
        *m.borrow_mut() = pins
            .into_iter()
            .map(|(k, v)| (k, v.trim().to_ascii_lowercase()))
            .collect();
    });
}

/// Clear all mounted cartridge asset pins (e.g. on deck reset / test teardown).
#[allow(dead_code)]
pub(crate) fn clear_cartridge_pin_map() {
    CARTRIDGE_PIN_MAP.with(|m| m.borrow_mut().clear());
}

/// Install or clear the active cartridge WGS84 origin `[lat_deg, lon_deg, alt_m]`.
/// Coordinator hook: populate from `registry.origin_wgs84()` when mounting/ejecting a cartridge deck.
#[allow(dead_code)]
pub(crate) fn set_cartridge_origin_wgs84(origin: Option<[f64; 3]>) {
    CARTRIDGE_ORIGIN_WGS84.with(|o| *o.borrow_mut() = origin);
}

/// Return the mounted cartridge WGS84 origin `[lat_deg, lon_deg, alt_m]`, if any.
pub(crate) fn cartridge_origin_wgs84() -> Option<[f64; 3]> {
    CARTRIDGE_ORIGIN_WGS84.with(|o| *o.borrow())
}

/// Return the effective catchment WGS84 origin, preferring the mounted cartridge origin
/// (`cotter-field-study.cartridge.q42.yaml`) and falling back to `CATCHMENT_ORIGIN_*` defaults.
pub(crate) fn catchment_origin_wgs84() -> (f64, f64, f64) {
    match cartridge_origin_wgs84() {
        Some([lat, lon, alt]) => (lat, lon, alt),
        None => (
            CATCHMENT_ORIGIN_LAT_DEG,
            CATCHMENT_ORIGIN_LON_DEG,
            CATCHMENT_ORIGIN_ALT_M,
        ),
    }
}

/// Look up the expected 64-hex SHA-256 pin for a clinical organ `.10d` asset from the
/// active mounted cartridge pin table (`data/ewm/cartridges/clinical-anatomy.cartridge.q42.yaml`).
/// Returns `""` when unmounted or when `asset_id` is absent.
pub(crate) fn clinical_expected_sha256(asset_id: &str) -> String {
    CARTRIDGE_PIN_MAP.with(|m| m.borrow().get(asset_id).cloned().unwrap_or_default())
}

/// Compatibility alias delegating to [`clinical_expected_sha256`].
#[cfg(test)]
pub(super) fn humancentrichealth_expected_sha256(asset_id: &str) -> String {
    clinical_expected_sha256(asset_id)
}

pub(super) fn is_explorer_tim_subject(raw: &str) -> bool {
    let clean = raw.trim().to_ascii_lowercase();
    clean.is_empty()
        || matches!(
            clean.as_str(),
            "explorer-tim"
                | "tim"
                | "tim-homo-sapiens"
                | "explorer-male-v3-skl1"
                | "player-explorer-male"
                | "player-explorer-female"
                | "homo-sapiens"
                | "homo_sapiens"
                | "homo-sapiens-male"
                | "self"
        )
}

pub(super) fn clean_anatomy_organ_slug(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return "whole-body-ecorche".to_string();
    }
    let clean: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .collect();
    if clean.is_empty() {
        "whole-body-ecorche".to_string()
    } else {
        clean
    }
}

pub(super) fn sanitize_anatomy_organ(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty()
        || matches!(
            trimmed.as_str(),
            "whole-body-ecorche"
                | "adult-male"
                | "adult-male-hero"
                | "hero"
                | "full"
                | "body"
                | "all"
        )
    {
        return "adult-male-hero".to_string();
    }
    if trimmed == "lungs" {
        return "lung-left".to_string();
    }
    if trimmed == "kidneys" {
        return "kidney-left".to_string();
    }
    let clean: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .collect();
    if clean.is_empty() {
        "adult-male-hero".to_string()
    } else {
        clean
    }
}

pub(super) fn humancentrichealth_asset_spec(organ: &str) -> (String, String) {
    let clean = sanitize_anatomy_organ(organ);
    if clean == "adult-male-hero" {
        (
            "humancentrichealth-adult-male-hero".to_string(),
            format!(
                "{HUMANCENTRICHEALTH_RAW_BASE}/anatomyAtlas-adult-male/main/dist/adult-male-hero-v2-emf.10d"
            ),
        )
    } else {
        (
            format!("humancentrichealth-organ-{clean}"),
            format!(
                "{HUMANCENTRICHEALTH_RAW_BASE}/anatomyAtlas-{clean}/main/dist/{clean}-hero-v2-emf.10d"
            ),
        )
    }
}

/// Resolve all clinical `.10d` organ assets for `organ`, mounting **both** bilateral halves
/// simultaneously when `"lungs"` (`lung-left` + `lung-right`) or `"kidneys"` (`kidney-left` +
/// `kidney-right`) is requested (`WP-48`).
pub(super) fn humancentrichealth_asset_specs(organ: &str) -> Vec<(String, String)> {
    let clean_raw = clean_anatomy_organ_slug(organ);
    match clean_raw.as_str() {
        "lungs" => vec![
            humancentrichealth_asset_spec("lung-left"),
            humancentrichealth_asset_spec("lung-right"),
        ],
        "kidneys" => vec![
            humancentrichealth_asset_spec("kidney-left"),
            humancentrichealth_asset_spec("kidney-right"),
        ],
        _ => vec![humancentrichealth_asset_spec(organ)],
    }
}

/// Fail-closed clinical `.10d` container validator (`WP-48`): verifies `10d\0` magic, minimum
/// header length (`>= 64 B`), and computes/pins a non-empty 64-hex SHA-256 digest before any
/// bytes are admitted into `QualiaPortal`.
#[cfg(test)]
pub(super) fn verify_and_pin_clinical_10d_bytes(
    asset_id: &str,
    raw: &[u8],
    expected_sha256: Option<&str>,
) -> Result<String, String> {
    if raw.len() < 64 || &raw[0..4] != b"10d\0" {
        return Err(format!(
            "Clinical organ {asset_id} rejected: missing 10d\\0 container magic (len={})",
            raw.len()
        ));
    }
    let digest = super::super::hash(raw);
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "Clinical organ {asset_id} rejected: invalid SHA-256 digest"
        ));
    }
    if let Some(exp) = expected_sha256.filter(|s| !s.is_empty()) {
        if !exp.eq_ignore_ascii_case(&digest) {
            return Err(format!(
                "Clinical organ {asset_id} SHA-256 pin mismatch (expected {exp}, got {digest})"
            ));
        }
    }
    Ok(digest)
}
