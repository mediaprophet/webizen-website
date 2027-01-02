// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Hydrates data-driven Cotter vehicles, community grounds SHA-256 digests,
//! default spawn, and `drive-simulation.vibe` from `cotter-vehicles-and-grounds.q42.yaml`.

use super::super::*;
use std::collections::BTreeMap;

const VEHICLES_AND_GROUNDS_URL: &str = "/data/ewm/cartridges/cotter-vehicles-and-grounds.q42.yaml";
const VEHICLES_AND_GROUNDS_ID: &str = "cotter-vehicles-and-grounds";

pub(super) async fn hydrate_vehicles_and_grounds() {
    crate::runtime::play::vehicles::thermal_vibe::spawn_drive_simulation_vibe_loader();
    crate::runtime::play::vehicles::workshop_vibe::spawn_rig_workshop_vibe_loader();
    let Some(expected) = crate::runtime::federation::resolve_in_repo_manifest_digest(
        VEHICLES_AND_GROUNDS_ID,
        VEHICLES_AND_GROUNDS_URL,
    ) else {
        web_sys::console::warn_1(
            &"[webizen::cartridge] missing verified pin for cotter-vehicles-and-grounds.q42.yaml; skipping hydration"
                .into(),
        );
        return;
    };
    let Ok(raw) = bytes(VEHICLES_AND_GROUNDS_URL, 512 * 1024).await else {
        return;
    };
    if !expected.verify_bytes(&raw) {
        web_sys::console::warn_1(
            &"[webizen::cartridge] digest mismatch for cotter-vehicles-and-grounds.q42.yaml; rejected"
                .into(),
        );
        return;
    }
    let Ok(doc) = webizen_cartridge::parse_yaml_value::<Value>(&raw) else {
        return;
    };

    if let Some(sp) = doc.get("default_spawn") {
        if let Some(arr) = sp.get("position_enu_m").and_then(Value::as_array) {
            if arr.len() == 3 {
                let x = arr[0].as_f64().unwrap_or(0.0);
                let y = arr[1].as_f64().unwrap_or(0.0);
                let z = arr[2].as_f64().unwrap_or(0.0);
                let yaw = sp.get("yaw_rad").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                if x.is_finite() && y.is_finite() && z.is_finite() && yaw.is_finite() {
                    crate::runtime::locomotion::set_cartridge_default_spawn(Some(([x, y, z], yaw)));
                }
            }
        }
    }

    if let Some(offsets_obj) = doc.get("vehicle_origin_offsets").and_then(Value::as_object) {
        let mut offsets = BTreeMap::new();
        for (k, v) in offsets_obj {
            let Some(arr) = v.get("origin_offset_m").and_then(Value::as_array) else {
                continue;
            };
            if arr.len() != 3 {
                continue;
            }
            let x = arr[0].as_f64().unwrap_or(0.0);
            let y = arr[1].as_f64().unwrap_or(0.0);
            let z = arr[2].as_f64().unwrap_or(0.0);
            let yaw = v.get("origin_yaw_rad").and_then(Value::as_f64).unwrap_or(0.0);
            offsets.insert(k.clone(), ([x, y, z], yaw));
        }
        if !offsets.is_empty() {
            crate::runtime::play::set_vehicle_origin_offsets(offsets);
        }
    }

    if let Some(cg_arr) = doc.get("community_grounds_assets").and_then(Value::as_array) {
        let mut pins = BTreeMap::new();
        for entry in cg_arr {
            let Some(id) = entry.get("id").and_then(Value::as_str) else { continue };
            let Some(sha) = entry.get("sha256").and_then(Value::as_str) else { continue };
            if sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
                let norm = sha.to_ascii_lowercase();
                if let Some(url) = entry.get("url").and_then(Value::as_str).filter(|u| !u.trim().is_empty()) {
                    pins.insert(url.trim().to_string(), norm.clone());
                }
                pins.insert(id.to_string(), norm);
            }
        }
        if !pins.is_empty() {
            crate::runtime::play::set_community_grounds_digests(pins);
        }
    }
}
