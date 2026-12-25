//! Runtime cartridge hot-mount adapter wiring `CartridgeDeck` into live `World` state
//! (`.q42.yaml`, `.cborld`, `.q42`, `.vibe`, `.n3`, `.10d`, `.hmc` with zero WASM recompilation).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::*;
use webizen_cartridge::ContainerKind;

pub(crate) fn mount_cartridge_bytes_into_world(
    state: &Shared,
    name: &str,
    bytes: &[u8],
) -> Result<String, JsValue> {
    let info = crate::cartridge_bridge::mount_cartridge_raw_bytes(name, bytes).map_err(err)?;
    let mut w = state
        .try_borrow_mut()
        .map_err(|_| err("World state busy; retry cartridge insert"))?;
    match info.kind.as_str() {
        k if k == ContainerKind::YamlLdQ42.as_str()
            || k == ContainerKind::CborLd.as_str()
            || k == ContainerKind::CartridgeManifestJson.as_str() =>
        {
            let receipt = crate::cartridge_bridge::mount_cartridge_manifest_bytes(
                bytes,
                &format!("drop:{name}"),
                true,
            )
            .map_err(err)?;
            play::set_cartridge_pin_map(crate::cartridge_bridge::cartridge_pin_map_snapshot());
            play::set_cartridge_origin_wgs84(crate::cartridge_bridge::cartridge_origin_wgs84());
            if let Some(rig) = crate::cartridge_bridge::cartridge_realism_rig() {
                w.portal.set_exposure_compensation(rig.exposure_ev.clamp(-8.0, 8.0));
                if let Ok(val) = serde_json::to_value(&rig) {
                    w.receipt["spatial_runtime"]["realism_rig"] = val;
                }
            }
            Ok(format!(
                "Mounted cartridge '{}' ({} assets, {} species).",
                receipt.title, receipt.asset_count, receipt.species_count
            ))
        }
        k if k == ContainerKind::Q42.as_str() => {
            let tag = name.trim_end_matches(".q42");
            knowledge::admit(&mut w.host, bytes, tag, name).map_err(err)?;
            Ok(format!("Admitted Q42 volume '{name}' ({} bytes).", bytes.len()))
        }
        k if k == ContainerKind::N3Logic.as_str() => {
            let tag = name.trim_end_matches(".n3").trim_end_matches(".ttl");
            Ok(format!(
                "Verified N3Logic cartridge '{tag}' ({} bytes, sha256={}…).",
                bytes.len(),
                &info.sha256[..12.min(info.sha256.len())]
            ))
        }
        k if k == ContainerKind::VibeScript.as_str() => {
            let src = String::from_utf8(bytes.to_vec()).map_err(err)?;
            let w_ref = &mut *w;
            let _ = policy::evaluate(&mut w_ref.host, &src, "world_settings", &[]);
            vibe_theme::evaluate_and_apply_vibe_theme(&mut w_ref.host, &src, &w_ref.canvas);
            w_ref.source = src;
            Ok(format!("Loaded VibeScript cartridge '{name}' ({} bytes).", bytes.len()))
        }
        k if k == ContainerKind::TenD.as_str() || k == ContainerKind::Hmc.as_str() => {
            let asset = Asset {
                id: name
                    .trim_end_matches(".10d")
                    .trim_end_matches(".hmc")
                    .to_string(),
                url: format!("/drop/{name}"),
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: info.sha256.clone(),
                placements: Vec::new(),
            };
            let js_obj = js_sys::Object::new();
            js_sys::Reflect::set(&js_obj, &"bytes".into(), &js_sys::Uint8Array::from(bytes))?;
            js_sys::Reflect::set(&js_obj, &"id".into(), &asset.id.clone().into())?;
            for c in ["r", "g", "b", "a"] {
                js_sys::Reflect::set(&js_obj, &c.into(), &JsValue::from_f64(1.0))?;
            }
            let batch = js_sys::Array::of1(&js_obj);
            let _ = w.portal.load_scene_assets(&batch)?;
            if !w.scene.assets.iter().any(|a| a.id == asset.id) {
                w.scene.assets.push(asset);
            }
            Ok(format!(
                "Mounted {} cartridge '{name}' ({} bytes).",
                if info.kind == ContainerKind::Hmc.as_str() {
                    "HMC"
                } else {
                    "10D"
                },
                bytes.len()
            ))
        }
        _ => Ok(format!(
            "Verified {} cartridge '{name}' (sha256={}…).",
            info.kind,
            &info.sha256[..12.min(info.sha256.len())]
        )),
    }
}
