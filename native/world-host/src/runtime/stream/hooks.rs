//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Streaming telemetry publication, coalesced tick hooks, and async asset worker pool.

use super::super::*;
use super::admit_fetch::fetch_verified_asset;
use super::FORCE_TICK_COALESCE_MS;

/// Live streaming & eviction telemetry snapshot published on `window.__webizenStreamStats`.
#[derive(Clone, Debug, Default)]
pub struct StreamStatsSnapshot {
    pub total_streamed_in: u64,
    pub total_evicted_out: u64,
    pub resident_assets: usize,
    pub worker_active: bool,
    pub worker_inflight: u64,
    pub worker_completed: u64,
    pub active_tile_tx: i32,
    pub active_tile_ty: i32,
    pub active_tile_count: usize,
    pub last_eviction_reason: String,
    pub last_stream_note: String,
    pub last_error: Option<String>,
    pub resident_bytes: u64,
    pub resident_triangles: u64,
    pub budget_max_bytes: u64,
    pub budget_max_triangles: u64,
    pub active_tier: String,
    pub streaming_phase: String,
    pub cache_entries: usize,
    pub tick_count: u64,
}

#[derive(Default)]
struct StreamCommandQueue {
    force_tick: bool,
    evict_lru_pending: usize,
    coalesced_dirty_since_ms: Option<f64>,
    last_force_tick_emitted_ms: f64,
}

thread_local! {
    static STREAM_COMMANDS: RefCell<StreamCommandQueue> = RefCell::new(StreamCommandQueue::default());
    static STREAM_HOOKS_INSTALLED: RefCell<bool> = const { RefCell::new(false) };
}

/// Request a debounced EWM streaming wave flush (`>= 450 ms` coalescing interval) so multi-kit
/// `.hmc` waves and dynamic admissions coalesce into a single GPU rebuild (`WP-02`).
pub(in crate::runtime) fn request_coalesced_force_tick() {
    let now_ms = web_sys::window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
        .unwrap_or(0.0);
    STREAM_COMMANDS.with(|q| {
        let mut q = q.borrow_mut();
        if q.last_force_tick_emitted_ms <= 0.0
            || (now_ms - q.last_force_tick_emitted_ms) >= FORCE_TICK_COALESCE_MS
        {
            q.force_tick = true;
            q.coalesced_dirty_since_ms = None;
            q.last_force_tick_emitted_ms = now_ms;
        } else if q.coalesced_dirty_since_ms.is_none() {
            q.coalesced_dirty_since_ms = Some(now_ms);
        }
    });
}

pub(super) fn publish_stream_note(note: &str) {
    if let Some(win) = web_sys::window() {
        let _ = js_sys::Reflect::set(
            &win,
            &JsValue::from_str("__webizenCatchmentStreamNote"),
            &JsValue::from_str(note),
        );
    }
}

pub(super) fn publish_stream_stats(stats: &StreamStatsSnapshot) {
    publish_stream_note(&stats.last_stream_note);
    let Some(win) = web_sys::window() else {
        return;
    };
    let payload = json!({
        "phase": stats.streaming_phase,
        "streaming_phase": stats.streaming_phase,
        "streamed_in": stats.total_streamed_in,
        "total_streamed_in": stats.total_streamed_in,
        "evicted": stats.total_evicted_out,
        "total_evicted_out": stats.total_evicted_out,
        "resident_assets": stats.resident_assets,
        "worker_active": stats.worker_active,
        "worker_inflight": stats.worker_inflight,
        "worker_completed": stats.worker_completed,
        "active_tile_tx": stats.active_tile_tx,
        "active_tile_ty": stats.active_tile_ty,
        "active_tile_count": stats.active_tile_count,
        "last_eviction_reason": stats.last_eviction_reason,
        "last_stream_note": stats.last_stream_note,
        "last_error": stats.last_error,
        "gpu_bytes": stats.resident_bytes,
        "resident_bytes": stats.resident_bytes,
        "resident_triangles": stats.resident_triangles,
        "gpu_budget_bytes": stats.budget_max_bytes,
        "budget_max_bytes": stats.budget_max_bytes,
        "triangle_budget": stats.budget_max_triangles,
        "budget_max_triangles": stats.budget_max_triangles,
        "active_tier": stats.active_tier,
        "cache_entries": stats.cache_entries,
        "tick_count": stats.tick_count,
    });
    if let Ok(json_str) = serde_json::to_string(&payload) {
        if let Ok(js_obj) = js_sys::JSON::parse(&json_str) {
            let _ = js_sys::Reflect::set(
                &win,
                &JsValue::from_str("__webizenStreamStats"),
                &js_obj,
            );
        }
    }
}

/// Install `window.__webizenStreamHooks = { forceTick(), evictLru() }` once for the page lifetime.
pub(super) fn install_stream_hooks() {
    let already = STREAM_HOOKS_INSTALLED.with(|flag| {
        let mut f = flag.borrow_mut();
        if *f {
            true
        } else {
            *f = true;
            false
        }
    });
    if already {
        return;
    }
    let Some(win) = web_sys::window() else {
        return;
    };
    let hooks = js_sys::Object::new();

    let force_cb = wasm_bindgen::closure::Closure::wrap(Box::new(move || -> JsValue {
        STREAM_COMMANDS.with(|q| {
            q.borrow_mut().force_tick = true;
        });
        let res = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&res, &"ok".into(), &JsValue::TRUE);
        let _ = js_sys::Reflect::set(&res, &"action".into(), &"forceTick".into());
        res.into()
    }) as Box<dyn FnMut() -> JsValue>);
    let _ = js_sys::Reflect::set(&hooks, &"forceTick".into(), force_cb.as_ref().unchecked_ref());
    force_cb.forget();

    let evict_cb = wasm_bindgen::closure::Closure::wrap(Box::new(move || -> JsValue {
        STREAM_COMMANDS.with(|q| {
            let mut q = q.borrow_mut();
            q.evict_lru_pending = q.evict_lru_pending.saturating_add(1);
            q.force_tick = true;
        });
        let res = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&res, &"ok".into(), &JsValue::TRUE);
        let _ = js_sys::Reflect::set(&res, &"action".into(), &"evictLru".into());
        res.into()
    }) as Box<dyn FnMut() -> JsValue>);
    let _ = js_sys::Reflect::set(&hooks, &"evictLru".into(), evict_cb.as_ref().unchecked_ref());
    evict_cb.forget();

    let _ = js_sys::Reflect::set(&win, &JsValue::from_str("__webizenStreamHooks"), &hooks);

    let rhizo_wake_win = wasm_bindgen::closure::Closure::wrap(Box::new(move |_e: web_sys::Event| {
        STREAM_COMMANDS.with(|q| {
            q.borrow_mut().force_tick = true;
        });
    }) as Box<dyn FnMut(web_sys::Event)>);
    let _ = win.add_event_listener_with_callback(
        "webizen:rhizosphere-toggle",
        rhizo_wake_win.as_ref().unchecked_ref(),
    );
    if let Some(d) = win.document() {
        let _ = d.add_event_listener_with_callback(
            "webizen:rhizosphere-toggle",
            rhizo_wake_win.as_ref().unchecked_ref(),
        );
    }
    rhizo_wake_win.forget();
}

/// Drain any queued `window.__webizenStreamHooks` calls or `window.__webizenStreamCmd` directives.
pub(super) fn take_pending_stream_commands() -> (bool, usize) {
    let mut cmd_force = false;
    let mut cmd_evict = 0usize;
    if let Some(win) = web_sys::window() {
        if let Ok(val) = js_sys::Reflect::get(&win, &JsValue::from_str("__webizenStreamCmd")) {
            if let Some(s) = val.as_string() {
                let norm = s.trim().to_ascii_lowercase();
                if matches!(norm.as_str(), "evict_lru" | "evictlru" | "evict") {
                    cmd_evict = 1;
                    cmd_force = true;
                } else if matches!(norm.as_str(), "force_tick" | "forcetick" | "tick") {
                    cmd_force = true;
                }
                let _ = js_sys::Reflect::set(
                    &win,
                    &JsValue::from_str("__webizenStreamCmd"),
                    &JsValue::NULL,
                );
            }
        }
    }
    let now_ms = web_sys::window()
        .and_then(|w| w.performance())
        .map(|p| p.now())
        .unwrap_or(0.0);
    STREAM_COMMANDS.with(|q| {
        let mut q = q.borrow_mut();
        let due_coalesced = q
            .coalesced_dirty_since_ms
            .is_some_and(|since| (now_ms - since) >= FORCE_TICK_COALESCE_MS);
        let force = q.force_tick || cmd_force || due_coalesced;
        let evict = q.evict_lru_pending.saturating_add(cmd_evict);
        if force {
            q.force_tick = false;
            q.coalesced_dirty_since_ms = None;
            q.last_force_tick_emitted_ms = now_ms;
        }
        q.evict_lru_pending = 0;
        (force, evict)
    })
}

/// Pure-Rust async asset verifier & Cache Storage fetcher (zero authored JavaScript or JS Worker).
pub(super) struct WorkerAssetPool {
    inflight: Rc<RefCell<u64>>,
    completed: Rc<RefCell<u64>>,
}

impl WorkerAssetPool {
    pub(super) fn new() -> Self {
        Self {
            inflight: Rc::new(RefCell::new(0)),
            completed: Rc::new(RefCell::new(0)),
        }
    }

    pub(super) fn is_active(&self) -> bool {
        *self.inflight.borrow() > 0
    }

    pub(super) fn inflight(&self) -> u64 {
        *self.inflight.borrow()
    }

    pub(super) fn completed(&self) -> u64 {
        *self.completed.borrow()
    }

    pub(super) async fn fetch_verified(
        &self,
        id: &str,
        logical_url: &str,
        expected_sha256: &str,
        allowlist: &[String],
        max_bytes: usize,
    ) -> Result<(Vec<u8>, String, bool), JsValue> {
        *self.inflight.borrow_mut() += 1;
        let outcome =
            fetch_verified_asset(id, logical_url, expected_sha256, allowlist, max_bytes, None)
                .await;
        {
            let mut inf = self.inflight.borrow_mut();
            *inf = inf.saturating_sub(1);
        }
        let (bytes, source) = outcome?;
        *self.completed.borrow_mut() += 1;
        Ok((bytes, source, false))
    }
}
