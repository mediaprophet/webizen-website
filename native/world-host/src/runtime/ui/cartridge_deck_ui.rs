//! Native DOM Cartridge Deck UI: mount/eject `.q42.yaml`, `.cborld`, `.hmc`, `.q42`, `.10d`,
//! `.vibe`, `.n3`, `.emf`, `.m64`, and `.qac` cartridges live with zero WASM recompilation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;
use super::state::button;
use wasm_bindgen::{closure::Closure, JsCast};
use wasm_bindgen_futures::spawn_local;
use web_sys::{DragEvent, File, HtmlInputElement};

pub(in super::super) fn publish_deck_window_state() {
    let Some(win) = web_sys::window() else {
        return;
    };
    let raw = crate::cartridge_bridge::list_mounted_cartridges_json();
    if let Ok(parsed) = js_sys::JSON::parse(&raw) {
        let _ = js_sys::Reflect::set(&win, &"__webizenCartridgeDeck".into(), &parsed);
    }
}

fn sync_play_cartridge_hooks() {
    play::set_cartridge_pin_map(crate::cartridge_bridge::cartridge_pin_map_snapshot());
    play::set_cartridge_origin_wgs84(crate::cartridge_bridge::cartridge_origin_wgs84());
}

fn refresh_slot_list(list_el: &Element, state: &Shared) {
    list_el.set_text_content(None);
    let raw = crate::cartridge_bridge::list_mounted_cartridges_json();
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return;
    };
    let Some(slots) = val
        .as_array()
        .or_else(|| val.get("slots").and_then(Value::as_array))
    else {
        return;
    };
    for slot in slots {
        let id = slot["id"].as_str().unwrap_or("unknown").to_string();
        let title = slot["title"].as_str().unwrap_or(&id).to_string();
        let kind = slot["kind"].as_str().unwrap_or("cartridge");
        let Ok(row) = doc().create_element("div") else {
            continue;
        };
        row.set_class_name("native-cartridge-row");
        if let Ok(label) = doc().create_element("span") {
            label.set_text_content(Some(&format!("{title} ({kind})")));
            let _ = row.append_child(&label);
        }
        if let Ok(eject_btn) = button(&row, "Eject") {
            let id_clone = id.clone();
            let list_clone = list_el.clone();
            let state_clone = state.clone();
            let _ = event(eject_btn.unchecked_ref(), "click", move |_| {
                match crate::cartridge_bridge::eject_cartridge_by_id(&id_clone) {
                    Ok(_) => {
                        sync_play_cartridge_hooks();
                        publish_deck_window_state();
                        refresh_slot_list(&list_clone, &state_clone);
                        text(
                            "native-world-status",
                            &format!("Ejected cartridge '{id_clone}'."),
                        );
                    }
                    Err(e) => show_error(err(e)),
                }
            });
        }
        let _ = list_el.append_child(&row);
    }
}

async fn ingest_file(file: File, state: Shared, list_el: Option<Element>) {
    let name = file.name();
    let Ok(ab_val) = JsFuture::from(file.array_buffer()).await else {
        show_error(err(format!("Failed reading cartridge file {name}")));
        return;
    };
    let bytes = js_sys::Uint8Array::new(&ab_val).to_vec();
    match crate::runtime::mount_cartridge_bytes_into_world(&state, &name, &bytes) {
        Ok(msg) => {
            sync_play_cartridge_hooks();
            publish_deck_window_state();
            if let Some(ref list) = list_el {
                refresh_slot_list(list, &state);
            }
            text("native-world-status", &msg);
        }
        Err(e) => show_error(e),
    }
}

pub(in super::super) fn install_cartridge_deck(
    parent: &Element,
    state: &Shared,
) -> Result<(), JsValue> {
    publish_deck_window_state();
    let details = doc().create_element("details")?;
    details.set_id("native-cartridge-deck");
    let summary = doc().create_element("summary")?;
    summary.set_text_content(Some("Cartridge Deck (hot-swap assets)"));
    details.append_child(&summary)?;

    let list_el = doc().create_element("div")?;
    list_el.set_id("native-cartridge-slots");
    details.append_child(&list_el)?;
    refresh_slot_list(&list_el, state);

    let input = doc()
        .create_element("input")?
        .dyn_into::<HtmlInputElement>()?;
    input.set_id("native-cartridge-file");
    input.set_type("file");
    input.set_accept(".q42.yaml,.yaml,.yml,.cborld,.vibe,.q42,.n3,.ttl,.10d,.hmc,.emf,.m64,.qac");
    input.set_attribute("aria-label", "Insert cartridge file")?;
    details.append_child(&input)?;

    let s_change = state.clone();
    let list_change = list_el.clone();
    event(input.unchecked_ref(), "change", move |e| {
        let Some(inp) = e
            .target()
            .and_then(|t| t.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(files) = inp.files() else {
            return;
        };
        for i in 0..files.length() {
            if let Some(file) = files.get(i) {
                let s = s_change.clone();
                let l = Some(list_change.clone());
                spawn_local(async move {
                    ingest_file(file, s, l).await;
                });
            }
        }
        inp.set_value("");
    })?;
    parent.append_child(&details)?;

    // Live drag-and-drop onto `#native-world` canvas (zero reload, zero WASM recompile).
    if let Some(canvas_el) = doc().get_element_by_id("native-world") {
        let dragover = Closure::<dyn FnMut(Event)>::new(|e: Event| {
            e.prevent_default();
        });
        let _ = canvas_el
            .add_event_listener_with_callback("dragover", dragover.as_ref().unchecked_ref());
        dragover.forget();

        let s_drop = state.clone();
        let list_drop = list_el;
        let drop_cb = Closure::<dyn FnMut(DragEvent)>::new(move |e: DragEvent| {
            e.prevent_default();
            let Some(dt) = e.data_transfer() else {
                return;
            };
            let Some(files) = dt.files() else {
                return;
            };
            for i in 0..files.length() {
                if let Some(file) = files.get(i) {
                    let s = s_drop.clone();
                    let l = Some(list_drop.clone());
                    spawn_local(async move {
                        ingest_file(file, s, l).await;
                    });
                }
            }
        });
        let _ = canvas_el
            .add_event_listener_with_callback("drop", drop_cb.as_ref().unchecked_ref());
        drop_cb.forget();
    }
    Ok(())
}
