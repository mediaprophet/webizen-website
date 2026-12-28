// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Real Web Worker streaming bridge (`RUNTIME-04`, `ENF-08`) backed by
//! `/world/asset-worker.js` and `etalon_wasm::WorkerSteward`.
//!
//! Emits `"Web Worker: active"` ONLY when confirmed via an explicit worker
//! self-report inside a real `WorkerGlobalScope`. Uses a single owned `onmessage`
//! and `onerror` closure per worker instance (cleared on `Drop`, zero per-request
//! `.forget()` leaks). Falls back transparently to main-thread `fetch_verified_asset`
//! when `Worker` creation fails or is unavailable, with honest status reporting.

use super::super::*;
use super::admit_fetch::fetch_verified_asset;
use crate::boot_policy::{
    select_worker_transport, should_confirm_worker_scope, worker_status_label, WorkerRuntimeStatus,
};
use etalon_wasm::{RequestToken, WorkerSteward};
use std::collections::HashMap;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

const WORKER_SCRIPT_URL: &str = "/world/asset-worker.js";

type PendingOutcome = Result<(Vec<u8>, String, bool), JsValue>;
type PendingSlot = Rc<RefCell<Option<PendingOutcome>>>;

struct WorkerInner {
    worker: Option<web_sys::Worker>,
    steward: WorkerSteward,
    status: WorkerRuntimeStatus,
    scope_label: String,
    transport_label: String,
    completed: u64,
    pending: HashMap<u64, (RequestToken, PendingSlot, js_sys::Function)>,
    on_message: Option<Closure<dyn FnMut(web_sys::MessageEvent)>>,
    on_error: Option<Closure<dyn FnMut(web_sys::Event)>>,
}

impl Drop for WorkerInner {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.set_onmessage(None);
            worker.set_onerror(None);
            worker.terminate();
        }
        self.on_message = None;
        self.on_error = None;
        self.steward.terminate();
        for (_, (_, slot, resolver)) in self.pending.drain() {
            *slot.borrow_mut() = Some(Err(err("Asset worker terminated")));
            let _ = resolver.call0(&JsValue::NULL);
        }
    }
}

/// Real Web Worker pool owning one dedicated worker script + `etalon_wasm::WorkerSteward`.
pub(in crate::runtime) struct WorkerAssetBridge {
    inner: Rc<RefCell<WorkerInner>>,
}

impl WorkerAssetBridge {
    pub(in crate::runtime) fn new() -> Self {
        let isolated = web_sys::window()
            .and_then(|w| js_sys::Reflect::get(&w, &"crossOriginIsolated".into()).ok())
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let transport_mode = select_worker_transport(isolated);
        let transport_label = match transport_mode {
            etalon_wasm::TransportMode::SharedArrayBufferRing => "transferable".to_string(),
            etalon_wasm::TransportMode::TransferableArrayBuffer => "transferable".to_string(),
        };

        let inner = Rc::new(RefCell::new(WorkerInner {
            worker: None,
            steward: WorkerSteward::new(isolated),
            status: WorkerRuntimeStatus::Initializing,
            scope_label: "unconfirmed".to_string(),
            transport_label,
            completed: 0,
            pending: HashMap::new(),
            on_message: None,
            on_error: None,
        }));

        let opts = web_sys::WorkerOptions::new();
        opts.set_type(web_sys::WorkerType::Module);
        opts.set_name("webizen-asset-worker");
        match web_sys::Worker::new_with_options(WORKER_SCRIPT_URL, &opts) {
            Ok(worker) => {
                let inner_msg = inner.clone();
                let on_message =
                    Closure::wrap(Box::new(move |ev: web_sys::MessageEvent| {
                        handle_worker_message(&inner_msg, ev);
                    }) as Box<dyn FnMut(web_sys::MessageEvent)>);
                let inner_err = inner.clone();
                let on_error = Closure::wrap(Box::new(move |_ev: web_sys::Event| {
                    let mut st = inner_err.borrow_mut();
                    st.status = WorkerRuntimeStatus::FallbackMainThread;
                    st.scope_label = "main-thread".to_string();
                    let pending_items: Vec<_> = st.pending.drain().collect();
                    for (_, (token, slot, resolver)) in pending_items {
                        st.steward.cancel_request(token);
                        *slot.borrow_mut() = Some(Err(err("Asset worker runtime error")));
                        let _ = resolver.call0(&JsValue::NULL);
                    }
                }) as Box<dyn FnMut(web_sys::Event)>);

                worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
                worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
                {
                    let mut st = inner.borrow_mut();
                    st.worker = Some(worker);
                    st.on_message = Some(on_message);
                    st.on_error = Some(on_error);
                }
            }
            Err(e) => {
                web_sys::console::warn_1(
                    &format!(
                        "[webizen::worker] dedicated Worker unavailable, falling back to main-thread fetch: {:?}",
                        e
                    )
                    .into(),
                );
                let mut st = inner.borrow_mut();
                st.status = WorkerRuntimeStatus::FallbackMainThread;
                st.scope_label = "main-thread".to_string();
            }
        }
        Self { inner }
    }

    pub(in crate::runtime) fn is_active(&self) -> bool {
        let st = self.inner.borrow();
        st.status == WorkerRuntimeStatus::ConfirmedWorkerGlobalScope
    }

    pub(in crate::runtime) fn status_label(&self) -> &'static str {
        worker_status_label(self.inner.borrow().status)
    }

    pub(in crate::runtime) fn scope_label(&self) -> String {
        self.inner.borrow().scope_label.clone()
    }

    pub(in crate::runtime) fn transport_label(&self) -> String {
        self.inner.borrow().transport_label.clone()
    }

    pub(in crate::runtime) fn inflight(&self) -> u64 {
        self.inner.borrow().steward.pending_count() as u64
    }

    pub(in crate::runtime) fn completed(&self) -> u64 {
        self.inner.borrow().completed
    }

    pub(in crate::runtime) async fn fetch_verified(
        &self,
        id: &str,
        logical_url: &str,
        expected_sha256: &str,
        allowlist: &[String],
        max_bytes: usize,
    ) -> Result<(Vec<u8>, String, bool), JsValue> {
        let worker_dispatch = {
            let mut st = self.inner.borrow_mut();
            let confirmed = st.status == WorkerRuntimeStatus::ConfirmedWorkerGlobalScope;
            if confirmed && st.worker.is_some() {
                st.steward.begin_request().ok().and_then(|token| {
                    let worker = st.worker.as_ref()?.clone();
                    Some((worker, token))
                })
            } else {
                None
            }
        };

        if let Some((worker, token)) = worker_dispatch {
            let slot: PendingSlot = Rc::new(RefCell::new(None));
            let resolved_url = super::super::resolve_fetch_url(logical_url);
            let wait_promise = js_sys::Promise::new(&mut |resolve, _reject| {
                let req = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&req, &"kind".into(), &"fetch-verify".into());
                let _ = js_sys::Reflect::set(&req, &"id".into(), &JsValue::from_f64(token.id as f64));
                let _ = js_sys::Reflect::set(&req, &"url".into(), &resolved_url.as_str().into());
                let _ = js_sys::Reflect::set(
                    &req,
                    &"expectedSha256".into(),
                    &expected_sha256.into(),
                );
                let _ = js_sys::Reflect::set(
                    &req,
                    &"maxBytes".into(),
                    &JsValue::from_f64(max_bytes as f64),
                );
                self.inner
                    .borrow_mut()
                    .pending
                    .insert(token.id, (token, slot.clone(), resolve));
                if let Err(post_err) = worker.post_message(&req) {
                    let mut st = self.inner.borrow_mut();
                    if let Some((tok, s, res)) = st.pending.remove(&token.id) {
                        st.steward.cancel_request(tok);
                        *s.borrow_mut() = Some(Err(post_err));
                        let _ = res.call0(&JsValue::NULL);
                    }
                }
            });
            let _ = JsFuture::from(wait_promise).await;
            let outcome = slot.borrow_mut().take();
            if let Some(Ok(ok)) = outcome {
                return Ok(ok);
            }
        }

        // Honest fallback when WorkerGlobalScope is unavailable or rejected the candidate.
        let (bytes, source) =
            fetch_verified_asset(id, logical_url, expected_sha256, allowlist, max_bytes, None)
                .await?;
        self.inner.borrow_mut().completed += 1;
        Ok((bytes, source, false))
    }
}

fn handle_worker_message(inner: &Rc<RefCell<WorkerInner>>, ev: web_sys::MessageEvent) {
    let data = ev.data();
    let kind = js_sys::Reflect::get(&data, &"kind".into())
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default();
    let scope = js_sys::Reflect::get(&data, &"scope".into())
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default();
    let in_worker = js_sys::Reflect::get(&data, &"inWorkerGlobalScope".into())
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if kind == "worker-ready" {
        let mut st = inner.borrow_mut();
        if should_confirm_worker_scope(&scope, in_worker) {
            st.status = WorkerRuntimeStatus::ConfirmedWorkerGlobalScope;
            st.scope_label = "WorkerGlobalScope".to_string();
            st.steward.set_ready();
            if let Some(t) = js_sys::Reflect::get(&data, &"transport".into())
                .ok()
                .and_then(|v| v.as_string())
            {
                st.transport_label = t;
            }
            if let Some(win) = web_sys::window() {
                let _ = js_sys::Reflect::set(
                    &win,
                    &"__webizenWorkerScope".into(),
                    &"WorkerGlobalScope".into(),
                );
                let stats_obj = js_sys::Reflect::get(&win, &"__webizenStreamStats".into())
                    .ok()
                    .filter(|v| v.is_object())
                    .unwrap_or_else(|| js_sys::Object::new().into());
                let _ = js_sys::Reflect::set(&stats_obj, &"worker_scope".into(), &"WorkerGlobalScope".into());
                let _ = js_sys::Reflect::set(&stats_obj, &"worker_active".into(), &JsValue::TRUE);
                let _ = js_sys::Reflect::set(
                    &stats_obj,
                    &"worker_status".into(),
                    &worker_status_label(st.status).into(),
                );
                let _ = js_sys::Reflect::set(
                    &stats_obj,
                    &"worker_transport".into(),
                    &st.transport_label.as_str().into(),
                );
                let _ = js_sys::Reflect::set(&win, &"__webizenStreamStats".into(), &stats_obj);
            }
            if let Some(el) = doc().get_element_by_id("native-stream-status") {
                el.set_text_content(Some(worker_status_label(st.status)));
            }
            web_sys::console::info_1(&worker_status_label(st.status).into());
        } else {
            st.status = WorkerRuntimeStatus::FallbackMainThread;
            st.scope_label = "main-thread".to_string();
        }
        return;
    }

    let req_id = js_sys::Reflect::get(&data, &"id".into())
        .ok()
        .and_then(|v| v.as_f64())
        .map(|n| n as u64)
        .unwrap_or(0);
    let mut st = inner.borrow_mut();
    let Some((token, slot, resolver)) = st.pending.remove(&req_id) else {
        return;
    };
    let ok_token = st.steward.complete_request(token);
    if kind == "fetch-ok" && ok_token && should_confirm_worker_scope(&scope, in_worker) {
        let url = js_sys::Reflect::get(&data, &"url".into())
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default();
        let bytes_res = js_sys::Reflect::get(&data, &"buffer".into()).map(|ab| {
            let arr = js_sys::Uint8Array::new(&ab);
            arr.to_vec()
        });
        match bytes_res {
            Ok(bytes) => {
                if js_sys::Reflect::get(&data, &"wasmWorkerActive".into())
                    .ok()
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                {
                    if let Some(worker_sha) =
                        js_sys::Reflect::get(&data, &"workerWasmSha256".into())
                            .ok()
                            .and_then(|v| v.as_string())
                    {
                        super::super::chunk_loader::record_worker_chunk_verified(&worker_sha);
                    }
                    if let Some(win) = web_sys::window() {
                        if let Ok(stats_obj) =
                            js_sys::Reflect::get(&win, &"__webizenStreamStats".into())
                        {
                            if stats_obj.is_object() {
                                let _ = js_sys::Reflect::set(
                                    &stats_obj,
                                    &"worker_wasm_active".into(),
                                    &JsValue::TRUE,
                                );
                            }
                        }
                    }
                }
                st.completed += 1;
                *slot.borrow_mut() = Some(Ok((bytes, url, true)));
            }
            Err(e) => {
                *slot.borrow_mut() = Some(Err(e));
            }
        }
    } else {
        let msg = js_sys::Reflect::get(&data, &"error".into())
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_else(|| "Worker fetch rejected".to_string());
        *slot.borrow_mut() = Some(Err(err(msg)));
    }
    drop(st);
    let _ = resolver.call0(&JsValue::NULL);
}
