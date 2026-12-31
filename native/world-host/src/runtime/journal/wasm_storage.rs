// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Optional Browser Local-Only Persistence Helpers (`wasm32` only).

use super::model::{LocalFieldJournal, JOURNAL_LOCAL_STORAGE_KEY, JOURNAL_OPFS_FILENAME};
use js_sys::{Array, Function, Object, Promise, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

fn js_err(context: &str, err: JsValue) -> String {
    format!("{context}: {:?}", err)
}

fn browser_local_storage() -> Result<JsValue, String> {
    let window = web_sys::window().ok_or_else(|| "window is unavailable".to_string())?;
    let storage = Reflect::get(&window, &JsValue::from_str("localStorage"))
        .map_err(|e| js_err("localStorage lookup failed", e))?;
    if storage.is_null() || storage.is_undefined() {
        return Err("window.localStorage is unavailable".to_string());
    }
    Ok(storage)
}

/// Persist `LocalFieldJournal` strictly into browser `window.localStorage` (local-only).
pub fn save_to_local_storage(journal: &LocalFieldJournal) -> Result<(), String> {
    let payload = journal.to_yaml_ld_pretty()?;
    let storage = browser_local_storage()?;
    let set_item = Reflect::get(&storage, &JsValue::from_str("setItem"))
        .map_err(|e| js_err("localStorage.setItem lookup failed", e))?
        .dyn_into::<Function>()
        .map_err(|_| "localStorage.setItem is not callable".to_string())?;
    set_item
        .call2(
            &storage,
            &JsValue::from_str(JOURNAL_LOCAL_STORAGE_KEY),
            &JsValue::from_str(&payload),
        )
        .map_err(|e| js_err("localStorage.setItem failed", e))?;
    Ok(())
}

/// Load `LocalFieldJournal` from browser `window.localStorage`, validating local-only scope.
pub fn load_from_local_storage() -> Result<Option<LocalFieldJournal>, String> {
    let storage = browser_local_storage()?;
    let get_item = Reflect::get(&storage, &JsValue::from_str("getItem"))
        .map_err(|e| js_err("localStorage.getItem lookup failed", e))?
        .dyn_into::<Function>()
        .map_err(|_| "localStorage.getItem is not callable".to_string())?;
    let value = get_item
        .call1(&storage, &JsValue::from_str(JOURNAL_LOCAL_STORAGE_KEY))
        .map_err(|e| js_err("localStorage.getItem failed", e))?;
    match value.as_string() {
        Some(raw) if !raw.trim().is_empty() => LocalFieldJournal::from_yaml_ld(&raw).map(Some),
        _ => Ok(None),
    }
}

async fn opfs_root_directory() -> Result<JsValue, String> {
    let window = web_sys::window().ok_or_else(|| "window is unavailable".to_string())?;
    let navigator = Reflect::get(&window, &JsValue::from_str("navigator"))
        .map_err(|e| js_err("navigator lookup failed", e))?;
    let storage = Reflect::get(&navigator, &JsValue::from_str("storage"))
        .map_err(|e| js_err("navigator.storage lookup failed", e))?;
    let get_dir = Reflect::get(&storage, &JsValue::from_str("getDirectory"))
        .map_err(|e| js_err("navigator.storage.getDirectory lookup failed", e))?
        .dyn_into::<Function>()
        .map_err(|_| "OPFS navigator.storage.getDirectory is unavailable".to_string())?;
    let promise = get_dir
        .call0(&storage)
        .map_err(|e| js_err("OPFS getDirectory call failed", e))?
        .dyn_into::<Promise>()
        .map_err(|_| "OPFS getDirectory did not return a Promise".to_string())?;
    JsFuture::from(promise)
        .await
        .map_err(|e| js_err("OPFS getDirectory rejected", e))
}

/// Persist `LocalFieldJournal` strictly into the browser Origin Private File System (OPFS).
pub async fn save_to_opfs(journal: &LocalFieldJournal) -> Result<(), String> {
    let payload = journal.to_yaml_ld_pretty()?;
    let root = opfs_root_directory().await?;

    let opts = Object::new();
    Reflect::set(&opts, &JsValue::from_str("create"), &JsValue::TRUE)
        .map_err(|e| js_err("OPFS options setup failed", e))?;

    let get_file = Reflect::get(&root, &JsValue::from_str("getFileHandle"))
        .map_err(|e| js_err("OPFS getFileHandle lookup failed", e))?
        .dyn_into::<Function>()
        .map_err(|_| "OPFS getFileHandle is not callable".to_string())?;
    let handle_promise = get_file
        .call2(&root, &JsValue::from_str(JOURNAL_OPFS_FILENAME), &opts)
        .map_err(|e| js_err("OPFS getFileHandle call failed", e))?
        .dyn_into::<Promise>()
        .map_err(|_| "OPFS getFileHandle did not return a Promise".to_string())?;
    let file_handle = JsFuture::from(handle_promise)
        .await
        .map_err(|e| js_err("OPFS getFileHandle rejected", e))?;

    let create_writable = Reflect::get(&file_handle, &JsValue::from_str("createWritable"))
        .map_err(|e| js_err("OPFS createWritable lookup failed", e))?
        .dyn_into::<Function>()
        .map_err(|_| "OPFS createWritable is not callable".to_string())?;
    let writable_promise = create_writable
        .call0(&file_handle)
        .map_err(|e| js_err("OPFS createWritable call failed", e))?
        .dyn_into::<Promise>()
        .map_err(|_| "OPFS createWritable did not return a Promise".to_string())?;
    let writable = JsFuture::from(writable_promise)
        .await
        .map_err(|e| js_err("OPFS createWritable rejected", e))?;

    let write_fn = Reflect::get(&writable, &JsValue::from_str("write"))
        .map_err(|e| js_err("OPFS writable.write lookup failed", e))?
        .dyn_into::<Function>()
        .map_err(|_| "OPFS writable.write is not callable".to_string())?;
    let write_promise = write_fn
        .call1(&writable, &JsValue::from_str(&payload))
        .map_err(|e| js_err("OPFS writable.write call failed", e))?
        .dyn_into::<Promise>()
        .map_err(|_| "OPFS writable.write did not return a Promise".to_string())?;
    JsFuture::from(write_promise)
        .await
        .map_err(|e| js_err("OPFS writable.write rejected", e))?;

    let close_fn = Reflect::get(&writable, &JsValue::from_str("close"))
        .map_err(|e| js_err("OPFS writable.close lookup failed", e))?
        .dyn_into::<Function>()
        .map_err(|_| "OPFS writable.close is not callable".to_string())?;
    let close_promise = close_fn
        .call0(&writable)
        .map_err(|e| js_err("OPFS writable.close call failed", e))?
        .dyn_into::<Promise>()
        .map_err(|_| "OPFS writable.close did not return a Promise".to_string())?;
    JsFuture::from(close_promise)
        .await
        .map_err(|e| js_err("OPFS writable.close rejected", e))?;

    Ok(())
}

/// Load `LocalFieldJournal` from browser OPFS; returns `Ok(None)` if no local journal exists yet.
pub async fn load_from_opfs() -> Result<Option<LocalFieldJournal>, String> {
    let root = opfs_root_directory().await?;
    let get_file = Reflect::get(&root, &JsValue::from_str("getFileHandle"))
        .map_err(|e| js_err("OPFS getFileHandle lookup failed", e))?
        .dyn_into::<Function>()
        .map_err(|_| "OPFS getFileHandle is not callable".to_string())?;
    let args = Array::of1(&JsValue::from_str(JOURNAL_OPFS_FILENAME));
    let handle_promise = match Reflect::apply(&get_file, &root, &args) {
        Ok(v) => v
            .dyn_into::<Promise>()
            .map_err(|_| "OPFS getFileHandle did not return a Promise".to_string())?,
        Err(_) => return Ok(None),
    };
    let file_handle = match JsFuture::from(handle_promise).await {
        Ok(h) => h,
        Err(_) => return Ok(None),
    };

    let get_blob = Reflect::get(&file_handle, &JsValue::from_str("getFile"))
        .map_err(|e| js_err("OPFS getFile lookup failed", e))?
        .dyn_into::<Function>()
        .map_err(|_| "OPFS getFile is not callable".to_string())?;
    let file_promise = get_blob
        .call0(&file_handle)
        .map_err(|e| js_err("OPFS getFile call failed", e))?
        .dyn_into::<Promise>()
        .map_err(|_| "OPFS getFile did not return a Promise".to_string())?;
    let file = JsFuture::from(file_promise)
        .await
        .map_err(|e| js_err("OPFS getFile rejected", e))?;

    let text_fn = Reflect::get(&file, &JsValue::from_str("text"))
        .map_err(|e| js_err("OPFS file.text lookup failed", e))?
        .dyn_into::<Function>()
        .map_err(|_| "OPFS file.text is not callable".to_string())?;
    let text_promise = text_fn
        .call0(&file)
        .map_err(|e| js_err("OPFS file.text call failed", e))?
        .dyn_into::<Promise>()
        .map_err(|_| "OPFS file.text did not return a Promise".to_string())?;
    let text_js = JsFuture::from(text_promise)
        .await
        .map_err(|e| js_err("OPFS file.text rejected", e))?;

    match text_js.as_string() {
        Some(raw) if !raw.trim().is_empty() => LocalFieldJournal::from_yaml_ld(&raw).map(Some),
        _ => Ok(None),
    }
}
