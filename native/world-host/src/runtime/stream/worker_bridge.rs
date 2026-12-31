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
const SAB_RING_MAGIC: i32 = 0x5341_4252; // "SABR"
const SAB_RING_VERSION: i32 = 1;
const SAB_HEADER_BYTES: u32 = 24;
const SAB_DEFAULT_MAX_PAYLOAD_BYTES: usize = 4 * 1024 * 1024;
const SAB_HARD_MAX_PAYLOAD_BYTES: usize = 16 * 1024 * 1024;

type PendingOutcome = Result<(Vec<u8>, String, bool), JsValue>;
type PendingSlot = Rc<RefCell<Option<PendingOutcome>>>;

struct WorkerInner {
    worker: Option<web_sys::Worker>,
    steward: WorkerSteward,
    status: WorkerRuntimeStatus,
    scope_label: String,
    transport_label: String,
    completed: u64,
    isolated: bool,
    sab_transfers: u64,
    ranged_wasm_inspections: u64,
    pending: HashMap<u64, (RequestToken, PendingSlot, js_sys::Function, Option<js_sys::SharedArrayBuffer>)>,
    on_message: Option<Closure<dyn FnMut(web_sys::MessageEvent)>>,
    on_error: Option<Closure<dyn FnMut(web_sys::Event)>>,
}

fn try_alloc_sab_packet(isolated: bool, payload_cap: usize) -> Option<js_sys::SharedArrayBuffer> {
    if !isolated || payload_cap == 0 || payload_cap > SAB_HARD_MAX_PAYLOAD_BYTES {
        return None;
    }
    if !js_sys::Reflect::has(&js_sys::global(), &"SharedArrayBuffer".into()).unwrap_or(false) {
        return None;
    }
    let cap_u32 = u32::try_from(payload_cap).ok()?;
    let total = SAB_HEADER_BYTES.checked_add(cap_u32)?;
    let sab = js_sys::SharedArrayBuffer::new(total);
    let hdr = js_sys::Int32Array::new(&sab);
    hdr.set_index(0, SAB_RING_MAGIC);
    hdr.set_index(1, SAB_RING_VERSION);
    hdr.set_index(2, cap_u32 as i32);
    hdr.set_index(3, 0);
    hdr.set_index(4, 0);
    hdr.set_index(5, 0);
    Some(sab)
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
        for (_, (_, slot, resolver, _)) in self.pending.drain() {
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
        let transport_label = "initializing".to_string();
        let _ = select_worker_transport(isolated);

        let inner = Rc::new(RefCell::new(WorkerInner {
            worker: None,
            steward: WorkerSteward::new(isolated),
            status: WorkerRuntimeStatus::Initializing,
            scope_label: "unconfirmed".to_string(),
            transport_label,
            completed: 0,
            isolated,
            sab_transfers: 0,
            ranged_wasm_inspections: 0,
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
                    for (_, (token, slot, resolver, _)) in pending_items {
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

    pub(in crate::runtime) fn sab_transfers(&self) -> u64 {
        self.inner.borrow().sab_transfers
    }

    pub(in crate::runtime) fn ranged_wasm_inspections(&self) -> u64 {
        self.inner.borrow().ranged_wasm_inspections
    }

    pub(in crate::runtime) async fn fetch_ranged_verified(
        &self,
        logical_url: &str,
        range_start: u64,
        range_end_inclusive: u64,
        max_bytes: usize,
    ) -> Result<(Vec<u8>, bool), JsValue> {
        if range_end_inclusive < range_start {
            return Err(err("Invalid worker ranged slice bounds"));
        }
        for _ in 0..50 {
            if self.inner.borrow().status != WorkerRuntimeStatus::Initializing {
                break;
            }
            super::sleep_ms(30).await;
        }
        let span_u64 = range_end_inclusive
            .checked_sub(range_start)
            .and_then(|d| d.checked_add(1))
            .ok_or_else(|| err("Invalid worker ranged slice span overflow"))?;
        let span = usize::try_from(span_u64)
            .map_err(|_| err("Worker ranged slice exceeds addressable memory"))?;
        let dispatch = {
            let mut st = self.inner.borrow_mut();
            if st.status == WorkerRuntimeStatus::ConfirmedWorkerGlobalScope && st.worker.is_some() {
                st.steward.begin_request().ok().and_then(|token| {
                    let worker = st.worker.as_ref()?.clone();
                    let sab = try_alloc_sab_packet(st.isolated, span.min(SAB_HARD_MAX_PAYLOAD_BYTES));
                    Some((worker, token, sab))
                })
            } else {
                None
            }
        };
        let Some((worker, token, sab)) = dispatch else {
            return Err(err("Dedicated asset worker unavailable for ranged HTTP 206 verification"));
        };
        let slot: PendingSlot = Rc::new(RefCell::new(None));
        let resolved_url = super::super::resolve_fetch_url(logical_url);
        let wait_promise = js_sys::Promise::new(&mut |resolve, _reject| {
            let req = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&req, &"kind".into(), &"fetch-verify".into());
            let _ = js_sys::Reflect::set(&req, &"id".into(), &JsValue::from_f64(token.id as f64));
            let _ = js_sys::Reflect::set(&req, &"url".into(), &resolved_url.as_str().into());
            let _ = js_sys::Reflect::set(&req, &"expectedSha256".into(), &"".into());
            let _ = js_sys::Reflect::set(&req, &"rangeStart".into(), &JsValue::from_f64(range_start as f64));
            let _ = js_sys::Reflect::set(&req, &"rangeEnd".into(), &JsValue::from_f64(range_end_inclusive as f64));
            let _ = js_sys::Reflect::set(&req, &"maxBytes".into(), &JsValue::from_f64(max_bytes as f64));
            if let Some(ref sab_buf) = sab {
                let _ = js_sys::Reflect::set(&req, &"sabControl".into(), sab_buf);
            }
            self.inner.borrow_mut().pending.insert(token.id, (token, slot.clone(), resolve, sab.clone()));
            if let Err(post_err) = worker.post_message(&req) {
                let mut st = self.inner.borrow_mut();
                if let Some((tok, s, res, _)) = st.pending.remove(&token.id) {
                    st.steward.cancel_request(tok);
                    *s.borrow_mut() = Some(Err(post_err));
                    let _ = res.call0(&JsValue::NULL);
                }
            }
        });
        let _ = JsFuture::from(wait_promise).await;
        let outcome = slot.borrow_mut().take();
        match outcome {
            Some(Ok((bytes, _url, used_worker))) => Ok((bytes, used_worker)),
            Some(Err(e)) => Err(e),
            None => Err(err("Worker ranged fetch dropped result")),
        }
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
                    let sab = try_alloc_sab_packet(
                        st.isolated,
                        max_bytes.min(SAB_DEFAULT_MAX_PAYLOAD_BYTES),
                    );
                    Some((worker, token, sab))
                })
            } else {
                None
            }
        };

        if let Some((worker, token, sab)) = worker_dispatch {
            let slot: PendingSlot = Rc::new(RefCell::new(None));
            let resolved_url = super::super::resolve_fetch_url(logical_url);
            let wait_promise = js_sys::Promise::new(&mut |resolve, _reject| {
                let req = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&req, &"kind".into(), &"fetch-verify".into());
                let _ = js_sys::Reflect::set(&req, &"id".into(), &JsValue::from_f64(token.id as f64));
                let _ = js_sys::Reflect::set(&req, &"url".into(), &resolved_url.as_str().into());
                let _ = js_sys::Reflect::set(&req, &"expectedSha256".into(), &expected_sha256.into());
                let _ = js_sys::Reflect::set(&req, &"maxBytes".into(), &JsValue::from_f64(max_bytes as f64));
                if let Some(ref sab_buf) = sab {
                    let _ = js_sys::Reflect::set(&req, &"sabControl".into(), sab_buf);
                }
                self.inner
                    .borrow_mut()
                    .pending
                    .insert(token.id, (token, slot.clone(), resolve, sab.clone()));
                if let Err(post_err) = worker.post_message(&req) {
                    let mut st = self.inner.borrow_mut();
                    if let Some((tok, s, res, _)) = st.pending.remove(&token.id) {
                        st.steward.cancel_request(tok);
                        *s.borrow_mut() = Some(Err(post_err));
                        let _ = res.call0(&JsValue::NULL);
                    }
                }
            });
            let _ = JsFuture::from(wait_promise).await;
            let outcome = slot.borrow_mut().take();
            return match outcome {
                Some(Ok(ok)) => Ok(ok),
                Some(Err(e)) => Err(e),
                None => Err(err("Worker fetch dropped result")),
            };
        }

        // Honest fallback only when WorkerGlobalScope is unavailable/unconfirmed.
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
            st.transport_label = "ready-awaiting-transfer".to_string();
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
                let _ = js_sys::Reflect::set(&stats_obj, &"worker_status".into(), &worker_status_label(st.status).into());
                let _ = js_sys::Reflect::set(&stats_obj, &"worker_transport".into(), &st.transport_label.as_str().into());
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
    let Some((token, slot, resolver, sab_opt)) = st.pending.remove(&req_id) else {
        return;
    };
    let ok_token = st.steward.complete_request(token);
    if kind == "fetch-ok" && ok_token && should_confirm_worker_scope(&scope, in_worker) {
        let url = js_sys::Reflect::get(&data, &"url".into())
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default();
        let reported_transport = js_sys::Reflect::get(&data, &"transport".into())
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_else(|| "transferable".to_string());
        let is_ranged = js_sys::Reflect::get(&data, &"ranged".into())
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let wasm_worker_active = js_sys::Reflect::get(&data, &"wasmWorkerActive".into())
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let (bytes_res, used_sab) = if reported_transport == "SharedArrayBufferRing" {
            if let Some(sab) = sab_opt {
                let hdr = js_sys::Int32Array::new(&sab);
                let magic = hdr.get_index(0);
                let version = hdr.get_index(1);
                let state = hdr.get_index(4);
                let cap = hdr.get_index(2);
                let len = hdr.get_index(3);
                if magic == SAB_RING_MAGIC && version == SAB_RING_VERSION && state == 1 && len >= 0 && len <= cap {
                    let view = js_sys::Uint8Array::new_with_byte_offset_and_length(
                        &sab,
                        SAB_HEADER_BYTES,
                        len as u32,
                    );
                    (Ok(view.to_vec()), true)
                } else {
                    (Err(err("Invalid SharedArrayBuffer ring header from worker")), false)
                }
            } else {
                (Err(err("Worker reported SharedArrayBufferRing without attached SAB")), false)
            }
        } else {
            let res = js_sys::Reflect::get(&data, &"buffer".into()).map(|ab| {
                js_sys::Uint8Array::new(&ab).to_vec()
            });
            (res, false)
        };
        match bytes_res {
            Ok(bytes) => {
                if used_sab {
                    st.sab_transfers = st.sab_transfers.saturating_add(1);
                    st.transport_label = "SharedArrayBufferRing".to_string();
                } else if st.sab_transfers == 0 {
                    st.transport_label = "transferable".to_string();
                }
                if is_ranged && wasm_worker_active {
                    st.ranged_wasm_inspections = st.ranged_wasm_inspections.saturating_add(1);
                }
                if wasm_worker_active {
                    if let Some(worker_sha) =
                        js_sys::Reflect::get(&data, &"workerWasmSha256".into())
                            .ok()
                            .and_then(|v| v.as_string())
                    {
                        super::super::chunk_loader::record_worker_chunk_verified(&worker_sha);
                    }
                }
                if let Some(win) = web_sys::window() {
                    if let Ok(stats_obj) = js_sys::Reflect::get(&win, &"__webizenStreamStats".into()) {
                        if stats_obj.is_object() {
                            let _ = js_sys::Reflect::set(&stats_obj, &"worker_transport".into(), &st.transport_label.as_str().into());
                            let _ = js_sys::Reflect::set(&stats_obj, &"sab_transfers".into(), &JsValue::from_f64(st.sab_transfers as f64));
                            let _ = js_sys::Reflect::set(&stats_obj, &"worker_ranged_wasm_inspections".into(), &JsValue::from_f64(st.ranged_wasm_inspections as f64));
                            if wasm_worker_active {
                                let _ = js_sys::Reflect::set(&stats_obj, &"worker_wasm_active".into(), &JsValue::TRUE);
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
