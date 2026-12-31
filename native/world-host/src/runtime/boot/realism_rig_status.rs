// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Fail-closed validation and honest receipt accounting for all 12 `CartridgeRealismRig`
//! fields plus `harding_flash_guard_hz_max`, recording all live `QualiaPortal` setters applied.

use super::super::*;

pub(super) struct AppliedRealismRigStatus {
    pub(super) validated_rig: webizen_cartridge::CartridgeRealismRig,
    pub(super) harding_flash_guard_hz_max: f64,
    pub(super) applied_portal_fields: Vec<&'static str>,
    pub(super) applied_host_guard_fields: Vec<&'static str>,
    pub(super) pending_upstream_portal_setters: Vec<&'static str>,
}

impl AppliedRealismRigStatus {
    pub(super) fn to_receipt_json(&self) -> Value {
        json!({
            "validated_rig": self.validated_rig,
            "harding_flash_guard_hz_max": self.harding_flash_guard_hz_max,
            "applied_portal_fields": self.applied_portal_fields,
            "applied_host_guard_fields": self.applied_host_guard_fields,
            "pending_upstream_portal_setters": self.pending_upstream_portal_setters,
        })
    }

    pub(super) fn from_applied(
        validated_rig: Option<webizen_cartridge::CartridgeRealismRig>,
        harding_flash_guard_hz_max: f64,
        applied_portal_fields: Vec<&'static str>,
    ) -> Self {
        Self {
            validated_rig: validated_rig.unwrap_or_default(),
            harding_flash_guard_hz_max,
            applied_portal_fields,
            applied_host_guard_fields: vec!["harding_flash_guard_hz_max"],
            pending_upstream_portal_setters: Vec::new(),
        }
    }
}

pub(super) fn validate_realism_rig_fail_closed(
    realism_rig: Option<&Value>,
) -> Result<(Option<webizen_cartridge::CartridgeRealismRig>, f64), JsValue> {
    let Some(val) = realism_rig else {
        return Ok((None, 2.95));
    };
    let parsed: webizen_cartridge::CartridgeRealismRig =
        serde_json::from_value(val.clone()).map_err(|e| err(format!("Invalid realism_rig: {e}")))?;
    if !parsed.exposure_ev.is_finite() || !(-8.0..=8.0).contains(&parsed.exposure_ev) {
        return Err(err("Invalid realism_rig.exposure_ev (expected finite [-8, 8])"));
    }
    if !parsed.volumetric_fog_density.is_finite() || parsed.volumetric_fog_density < 0.0 {
        return Err(err("Invalid realism_rig.volumetric_fog_density (expected finite >= 0)"));
    }
    if !parsed.emissive_bloom_strength.is_finite() || parsed.emissive_bloom_strength < 0.0 {
        return Err(err("Invalid realism_rig.emissive_bloom_strength (expected finite >= 0)"));
    }
    let hz = val["harding_flash_guard_hz_max"].as_f64().unwrap_or(2.95);
    if !hz.is_finite() || hz <= 0.0 || hz > 2.95 {
        return Err(err("Invalid harding_flash_guard_hz_max (expected finite (0, 2.95])"));
    }
    Ok((Some(parsed), hz))
}
