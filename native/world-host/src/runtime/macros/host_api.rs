//! World host integration entrypoints (`fire`, `travel_with_place`, `tick`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::err;
use super::live::Live;
use serde_json::Value;
use wasm_bindgen::JsValue;

pub fn fire(w: &mut super::super::World, action_id: &str) -> Result<(), JsValue> {
    let reduced = w.reduced;
    let message = {
        let live = w
            .macros
            .as_mut()
            .ok_or(err("Logic macros are not admitted"))?;
        live.fire(action_id, reduced)?
    };
    rebind(w)?;
    super::super::text("native-world-status", &message);
    w.receipt["camp"] = w
        .macros
        .as_ref()
        .map(Live::receipt)
        .unwrap_or(Value::Null);
    Ok(())
}

pub fn travel_with_place(w: &mut super::super::World, x: f32, z: f32) -> Result<(), JsValue> {
    let reduced = w.reduced;
    let moved = match w.macros.as_mut() {
        Some(live) => live.travel_to(x, z, reduced)?,
        None => false,
    };
    if moved {
        rebind(w)?;
        if let Some(live) = w.macros.as_ref() {
            super::super::text("native-world-status", live.travel_status());
            w.receipt["camp"] = live.receipt();
        }
    }
    Ok(())
}

pub fn tick(w: &mut super::super::World, dt_ms: f32) -> Result<(), JsValue> {
    let reduced = w.reduced;
    let dirty = w
        .macros
        .as_mut()
        .map(|live| live.tick(dt_ms, reduced))
        .unwrap_or(false);
    if dirty {
        rebind(w)?;
        if let Some(live) = w.macros.as_ref() {
            w.receipt["camp"] = live.receipt();
        }
    }
    Ok(())
}

fn rebind(w: &mut super::super::World) -> Result<(), JsValue> {
    let upload = w.upload.clone();
    if upload.is_null() {
        return Ok(());
    }
    let scene = w.scene.clone();
    let overlay = w.macros.clone();
    let receipt =
        super::super::instances::bind_resident(&mut w.portal, &scene, &upload, overlay.as_ref())?;
    w.receipt["instances"] = receipt;
    Ok(())
}
