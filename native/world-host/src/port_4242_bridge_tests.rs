use super::*;
use crate::native_accelerator::{AcceleratorBackend, HostOsTarget};

#[test]
fn loopback_url_validation_rejects_non_loopback() {
    assert!(validate_loopback_base_url("http://127.0.0.1:4242").is_ok());
    assert!(validate_loopback_base_url("http://localhost:4242/").is_ok());
    assert!(validate_loopback_base_url("https://127.0.0.1:4242").is_err());
    assert!(validate_loopback_base_url("http://192.168.1.10:4242").is_err());
    assert!(validate_loopback_base_url("http://example.com:4242").is_err());
    assert!(validate_loopback_base_url("http://127.0.0.1:4242/path").is_err());
}

#[test]
fn reconcile_switches_between_native_connected_and_wasm_fallback() {
    let wasm_probe = AcceleratorProbeInput {
        os: HostOsTarget::WebAssembly,
        webgpu_available: true,
        webgl2_available: true,
        ..Default::default()
    };

    let offline = reconcile_discovery(DEFAULT_DAEMON_BASE_URL, None, None, None, &wasm_probe, None);
    assert_eq!(offline.execution_mode, BridgeExecutionMode::StandaloneWasmFallback);
    assert!(offline.wasm_fallback_active);
    assert!(offline.accelerator.wasm_active);
    assert_eq!(offline.accelerator.primary_backend, AcceleratorBackend::WasmWebGpu);

    let health = Some(DaemonHealthSnapshot {
        status: "active".into(),
        engine: "qualia-core-db".into(),
        qdnf_active: true,
        meters_active: true,
        permissive_commons_sentinel_active: true,
        anvil_backend: Some("vulkan".into()),
        compute_lane: Some("cuda".into()),
        ..Default::default()
    });
    let pair = Some(PairSessionResponse {
        paired: true,
        session_token: Some("tok-123".into()),
        active_backend: Some("vulkan".into()),
        compute_lane: Some("cuda".into()),
        qdnf_active: true,
        meters_active: true,
        ..Default::default()
    });
    let online = reconcile_discovery(DEFAULT_DAEMON_BASE_URL, health, None, pair, &wasm_probe, None);
    assert_eq!(online.execution_mode, BridgeExecutionMode::NativeConnected);
    assert!(!online.wasm_fallback_active);
    assert!(!online.accelerator.wasm_active);
    assert_eq!(online.accelerator.primary_backend, AcceleratorBackend::Vulkan);
    assert_eq!(online.accelerator.compute_lane, Some(AcceleratorBackend::Cuda));
    assert_eq!(online.session_token.as_deref(), Some("tok-123"));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn loopback_client_pairs_and_routes_when_mock_server_is_online() {
    use native_client::NativeLoopbackClient;
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(false).unwrap();

    let server = std::thread::spawn(move || {
        for _ in 0..5 {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let first = req.lines().next().unwrap_or("");
            let body = if first.starts_with("GET /health ") {
                json!({
                    "status": "active",
                    "engine": "qualia-core-db",
                    "qdnf_active": true,
                    "meters_active": true,
                    "permissive_commons_sentinel_active": true,
                    "anvil_backend": "vulkan",
                    "compute_lane": "cuda"
                })
            } else if first.starts_with("GET /qdnf/status ") {
                json!({
                    "qdnf_active": true,
                    "meters_active": true,
                    "permissive_commons_sentinel_active": true,
                    "permissive_lane": "commons",
                    "peer_count": 2,
                    "active_backend": "vulkan",
                    "compute_lane": "cuda",
                    "meters": {
                        "energy_joules": { "milli_units": 420, "quality": "measured" },
                        "time_seconds": { "milli_units": 1500, "quality": "measured" },
                        "typed_compute": { "milli_units": 80, "quality": "estimated" },
                        "byte_time": { "milli_units": null, "quality": "unknown" },
                        "net_bytes": { "milli_units": 2048000, "quality": "measured" }
                    }
                })
            } else if first.starts_with("POST /qdnf/pair-session ") {
                json!({
                    "paired": true,
                    "session_token": "paired-loopback-token",
                    "session_id": "sess-1",
                    "active_backend": "vulkan",
                    "compute_lane": "cuda",
                    "qdnf_active": true,
                    "meters_active": true
                })
            } else if first.starts_with("POST /query ") {
                assert!(req.contains("X-Qualia-Token: paired-loopback-token"));
                json!({ "match_count": 3 })
            } else {
                json!({ "ok": true, "value": "42", "honesty": "live" })
            };
            let s = body.to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{s}",
                s.len()
            );
            stream.write_all(resp.as_bytes()).unwrap();
            let _ = stream.flush();
            let _ = stream.shutdown(std::net::Shutdown::Write);
        }
    });

    let base_url = format!("http://127.0.0.1:{}", addr.port());
    let client = NativeLoopbackClient::new(&base_url, 2000, 0).unwrap();
    let req = PairSessionRequest::for_webizen("https://webizen.au", "world-host-test", "nonce-1");
    let state = client.discover_and_pair(
        &req,
        &AcceleratorProbeInput {
            os: HostOsTarget::WebAssembly,
            webgpu_available: true,
            ..Default::default()
        },
    );
    assert_eq!(state.execution_mode, BridgeExecutionMode::NativeConnected);
    assert!(!state.wasm_fallback_active);
    assert_eq!(state.meters.energy_joules.milli_units, Some(420));
    assert_eq!(state.meters.byte_time.quality, "unknown");
    assert_eq!(state.meters.byte_time.milli_units, None);

    let q = client
        .route_q42_query("?s ?p ?o", state.session_token.as_deref())
        .unwrap();
    assert_eq!(q["match_count"], 3);
    let ev = client
        .route_vibe_eval("fn answer() { 42 }", Some("answer"), state.session_token.as_deref())
        .unwrap();
    assert_eq!(ev["ok"], true);
    server.join().unwrap();
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn loopback_client_falls_back_when_port_is_unreachable() {
    use native_client::NativeLoopbackClient;
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_port = listener.local_addr().unwrap().port();
    drop(listener);

    let client = NativeLoopbackClient::new(&format!("http://127.0.0.1:{closed_port}"), 250, 0).unwrap();
    let req = PairSessionRequest::for_webizen("https://webizen.au", "world-host-test", "nonce-2");
    let state = client.discover_and_pair(
        &req,
        &AcceleratorProbeInput {
            os: HostOsTarget::WebAssembly,
            webgpu_available: true,
            webgl2_available: true,
            ..Default::default()
        },
    );
    assert_eq!(state.execution_mode, BridgeExecutionMode::StandaloneWasmFallback);
    assert!(state.wasm_fallback_active);
    assert!(state.fallback_reason.is_some());
}

#[test]
fn sanctuary_quarantine_enforces_collect_not_equal_activate_and_qar_archival() {
    let mut ledger = SanctuaryQuarantineLedger::new();
    let iri = "qualia://construct/manifold/peer-proposal-01";
    ledger.collect_into_quarantine(
        iri,
        "/manifolds/peer-proposal-01.q42",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        1_765_000_000,
        1_765_000_120,
    );
    // Collected != Activated!
    assert!(!ledger.is_activated(iri));
    // Activation before policy verification fails closed.
    assert!(ledger.activate_with_user_consent(iri).is_err());
    assert!(!ledger.is_activated(iri));

    // Policy verification alone still does not activate without user consent.
    ledger.record_policy_verification(iri, true).unwrap();
    assert!(!ledger.is_activated(iri));

    // Explicit natural-person consent after policy verification activates cleanly.
    ledger.activate_with_user_consent(iri).unwrap();
    assert!(ledger.is_activated(iri));

    // Archiving to .qar prunes hot activation while preserving 4 bitemporal timestamps.
    let ts = ledger.archive_superseded_to_qar(iri, 1_765_003_600).unwrap();
    assert!(!ledger.is_activated(iri));
    assert_eq!(ts.archived_superseded_at_unix, Some(1_765_003_600));
}
