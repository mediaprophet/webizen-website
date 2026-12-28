// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Live `wasm32` browser hooks and HTTP 206 signed-mirror Range fetch for `runtime::federation`.

#![cfg(target_arch = "wasm32")]

use super::{
    attested_m2_claim, federation_telemetry_snapshot, initial_header_probe_range,
    locate_merkle_footer_range, mark_federated_mirror_degraded, record_hmc_range_transfer,
    record_merkle_tamper_rejection, record_mirror_failover, record_qdnf_route_resolved,
    route_federated_identifier, verify_hmc1_header_and_footer, verify_ranged_chunk,
    ByteRangeWindow, FederatedPeerClaim, MirrorDirectoryEntry, MirrorDirectoryPayload,
    MirrorHealthTracker, ProgressiveRangeBudgetGuard, SanctuaryPeerFederation,
    SignedMirrorDirectory, QECP_CTX_PEER_CLAIM, SE_AUSTRALIA_BIOREGION_CODE,
};
use crate::port_4242_bridge::BridgeExecutionMode;
use crate::qecp_signatures::{QecpManifestEnvelope, QecpSignatureAlg, QecpSigningKeypair};
use crate::runtime::instruments::civics_kit_hud::hmc_range_summary_from_federation;
use crate::runtime::verified_digest::VerifiedSha256;
use anvil_core::hmc_streaming::{
    AnvilHardwareTier, HmcChunkSliceRequest, HmcStreamingTier, HMC_PAGE_ALIGN_4096,
};
use anvil_core::p64_residency::P64ResidencyPhase;
use hmc_kit::{
    write_tier_b_hmc, HmcStreamInput, STREAM_ID_CREST_MANIFOLD_10D, STREAM_ID_TOKEN_SEMANTICS_Q42,
};
use ml_dsa::{ExpandedSigningKey, MlDsa65, Seed};
use qualia_qdnf::CbUsriCellTag;
use serde_json::json;
use std::cell::Cell;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{future_to_promise, JsFuture};

thread_local! {
    static FEDERATION_HOOKS_INSTALLED: Cell<bool> = const { Cell::new(false) };
}

/// WASM HTTP 206 byte-range fetch with automatic signed-mirror failover under `COEP: require-corp`.
pub async fn fetch_range_with_mirror_failover(
    directory: &SignedMirrorDirectory,
    logical_path: &str,
    window_range: ByteRangeWindow,
    visitor_cell: CbUsriCellTag,
    health: &mut MirrorHealthTracker,
) -> Result<(String, Vec<u8>), String> {
    directory.verify()?;
    let candidates = directory.resolve_failover_urls(logical_path, visitor_cell, health)?;
    let win = web_sys::window().ok_or_else(|| "No browser window".to_string())?;
    let expected_len = usize::try_from(window_range.byte_len())
        .map_err(|_| "Range window overflows usize".to_string())?;
    let mut last_err = String::from("No healthy mirrors");

    for cand in candidates {
        let headers = web_sys::Headers::new().map_err(|_| "Headers alloc failed".to_string())?;
        let _ = headers.set("Range", &window_range.http_range_header());
        let opts = web_sys::RequestInit::new();
        opts.set_method("GET");
        opts.set_headers(headers.unchecked_ref());
        if cand.url.starts_with("http://") || cand.url.starts_with("https://") {
            opts.set_mode(web_sys::RequestMode::Cors);
        } else {
            opts.set_mode(web_sys::RequestMode::SameOrigin);
        }
        let Ok(req) = web_sys::Request::new_with_str_and_init(&cand.url, &opts) else {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            continue;
        };
        let Ok(resp_val) = JsFuture::from(win.fetch_with_request(&req)).await else {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            last_err = format!("Network error on mirror {}", cand.mirror_id);
            continue;
        };
        let Ok(resp) = resp_val.dyn_into::<web_sys::Response>() else {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            continue;
        };
        if resp.status() != 206 {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            last_err = format!("Mirror {} returned HTTP {}", cand.mirror_id, resp.status());
            continue;
        }
        let Ok(ab_prom) = resp.array_buffer() else {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            continue;
        };
        let Ok(ab) = JsFuture::from(ab_prom).await else {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            continue;
        };
        let bytes = js_sys::Uint8Array::new(&ab).to_vec();
        if bytes.len() != expected_len {
            health.mark_degraded(&cand.mirror_id);
            record_mirror_failover();
            last_err = format!(
                "Mirror {} range length mismatch: got {}, expected {}",
                cand.mirror_id,
                bytes.len(),
                expected_len
            );
            continue;
        }
        return Ok((cand.mirror_id, bytes));
    }
    Err(last_err)
}

fn run_sync_federation_probe(mode: &str) -> serde_json::Value {
    let seed: Seed = [0x42u8; 32].into();
    let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&seed);
    let vk = sk.verifying_key();
    let q42 = [0x11u8; 256];
    let crest = [0x22u8; 1024];
    let streams = [
        HmcStreamInput {
            stream_id: STREAM_ID_TOKEN_SEMANTICS_Q42,
            codec: 0,
            flags: 0,
            stride_bytes: 48,
            payload: &q42,
        },
        HmcStreamInput {
            stream_id: STREAM_ID_CREST_MANIFOLD_10D,
            codec: 0,
            flags: 0,
            stride_bytes: 0,
            payload: &crest,
        },
    ];
    let mut bundle = vec![0u8; 32_768];
    let Ok(len) = write_tier_b_hmc(&streams, 0x4242, 0, &sk, &vk, &mut bundle) else {
        return json!({ "ok": false, "error": "write_tier_b_hmc failed" });
    };
    let bundle = &bundle[..len];
    let probe = initial_header_probe_range();
    let header_slice = &bundle[probe.start as usize..(probe.end_inclusive as usize + 1).min(len)];
    let Ok(footer_win) = locate_merkle_footer_range(header_slice) else {
        return json!({ "ok": false, "error": "locate_merkle_footer_range failed" });
    };
    let footer_slice = &bundle[footer_win.start as usize..=footer_win.end_inclusive as usize];
    let mut guard = ProgressiveRangeBudgetGuard::for_hardware_tier(
        AnvilHardwareTier::H3,
        P64ResidencyPhase::Live10dSimulation,
    );
    let Ok(manifest) = verify_hmc1_header_and_footer(header_slice, footer_slice, &vk, &guard.budget)
    else {
        return json!({ "ok": false, "error": "verify_hmc1_header_and_footer failed" });
    };
    let Ok(win0) = manifest.chunk_range(0) else {
        return json!({ "ok": false, "error": "chunk_range failed" });
    };
    let chunk0 = &bundle[win0.start as usize..=win0.end_inclusive as usize];

    match mode {
        "merkle-ok" => {
            let candidates = [(
                0usize,
                HmcChunkSliceRequest::new(
                    HmcStreamingTier::Tier2MidRangeDetail,
                    HMC_PAGE_ALIGN_4096,
                    32 * 1024,
                ),
            )];
            let plan = guard.plan_chunk_ranges(
                7,
                &candidates,
                1_048_576,
                manifest.metadata_bytes_transferred(),
                18.0,
                1.0,
                2_000,
                false,
                &attested_m2_claim(),
                true,
            );
            match (verify_ranged_chunk(&manifest, 0, chunk0), plan) {
                (Ok(receipt), Ok(p)) => {
                    record_hmc_range_transfer(
                        "hmc1-merkle-probe",
                        manifest.metadata_bytes_transferred() + receipt.payload_len,
                        manifest.total_bundle_bytes(),
                        1,
                        "wasm-merkle-hmc1",
                        true,
                    );
                    json!({
                        "ok": true,
                        "merkle_verified": true,
                        "stream_id": receipt.stream_id,
                        "merkle_depth": receipt.merkle_depth,
                        "blake3_hex": receipt.blake3_hex,
                        "initial_pull_ratio": p.initial_pull_ratio(),
                    })
                }
                (Err(e), _) | (_, Err(e)) => json!({ "ok": false, "error": e.to_string() }),
            }
        }
        "merkle-tamper-1byte" => {
            let mut tampered = chunk0.to_vec();
            tampered[17] ^= 0x01;
            let err = verify_ranged_chunk(&manifest, 0, &tampered);
            let rejected = err.is_err();
            if rejected {
                record_merkle_tamper_rejection();
            }
            json!({
                "ok": rejected,
                "rejected": rejected,
                "reason": err.err().map(|e| e.to_string()).unwrap_or_default(),
            })
        }
        "peer-quarantine" => {
            let mut fed = SanctuaryPeerFederation::new();
            let default_deny_blocked = fed.consented_peer_sync_url().is_err()
                && fed.consented_solid_bridge_url().is_err();
            let kp = QecpSigningKeypair::from_domain_label(
                QecpSignatureAlg::Ed25519MlDsa65,
                "webizen-wasm-peer-probe",
            )
            .expect("peer kp");
            let mut c = FederatedPeerClaim {
                claim_id: "wasm-probe-claim".into(),
                subject_iri: "qualia://spatial/webizen/cotter-corridor/river-pontoon".into(),
                manifold_iri: "sanctuary://peer/wasm-probe".into(),
                q42_url: "/data/ewm/civics-grounds/place.q42".into(),
                payload_sha256: VerifiedSha256::compute(b"pontoon-deck-audit"),
                author_did: "did:qi:natural_person_probe".into(),
                assertion_summary: "Pontoon deck check".into(),
                created_unix: 1_798_360_000,
                ingested_unix: 1_798_360_010,
                maturity_tier_tag: "M2".into(),
                attested_solely_by_probabilistic_agent: false,
                uses_legacy_hex_color_fallback: false,
                qecp_signature: QecpManifestEnvelope {
                    signer_identifier: String::new(),
                    signature_alg: String::new(),
                    public_key_hex: String::new(),
                    signature_hex: String::new(),
                },
            };
            c.qecp_signature = kp
                .sign_manifest_envelope(&c.author_did, QECP_CTX_PEER_CLAIM, &c.canonical_signing_bytes())
                .expect("sign");
            let collected = fed.collect_peer_claim(c).is_ok();
            let premature_blocked = fed.activate_consented_claim("sanctuary://peer/wasm-probe").is_err();
            let verified = fed.verify_quarantined_claim("sanctuary://peer/wasm-probe").is_ok();
            let activated = fed.activate_consented_claim("sanctuary://peer/wasm-probe").is_ok();
            json!({
                "ok": default_deny_blocked && collected && premature_blocked && verified && activated,
                "default_deny_blocked": default_deny_blocked,
                "premature_activate_blocked": premature_blocked,
                "status": fed.status_json(BridgeExecutionMode::StandaloneWasmFallback),
            })
        }
        "qdnf-route" => {
            let r = route_federated_identifier("qualia://intenteco/cotter-bend-river/dist/cotter-bend-river.hmc");
            if r.is_ok() {
                record_qdnf_route_resolved();
            }
            json!({ "ok": r.is_ok(), "route": r.ok() })
        }
        "civics-hud-summary" => {
            let summary = hmc_range_summary_from_federation("cotter-bend-river")
                .or_else(|| hmc_range_summary_from_federation("hmc1-merkle-probe"));
            json!({
                "ok": summary.is_some(),
                "summary": summary.unwrap_or_default(),
                "telemetry": federation_telemetry_snapshot(),
            })
        }
        _ => json!({ "ok": false, "error": format!("Unknown federation probe mode: {mode}") }),
    }
}

/// Install live `window.__webizenFederationVerifyRange` & `window.__webizenFederationFetchRange`
/// hooks once per browser session so CP-5A can exercise the real compiled WASM federation stack.
pub fn install_federation_window_hooks() {
    if FEDERATION_HOOKS_INSTALLED.with(|c| c.get()) {
        return;
    }
    let Some(win) = web_sys::window() else { return; };
    FEDERATION_HOOKS_INSTALLED.with(|c| c.set(true));

    let verify_cb = Closure::wrap(Box::new(|mode: String| -> JsValue {
        let out = run_sync_federation_probe(&mode);
        js_sys::JSON::parse(&out.to_string()).unwrap_or(JsValue::NULL)
    }) as Box<dyn FnMut(String) -> JsValue>);
    let _ = js_sys::Reflect::set(
        &win,
        &JsValue::from_str("__webizenFederationVerifyRange"),
        verify_cb.as_ref(),
    );
    verify_cb.forget();

    let fetch_cb = Closure::wrap(Box::new(
        |logical_path: String, start: f64, len: f64, mirrors_csv: String| -> js_sys::Promise {
            future_to_promise(async move {
                let win_range = ByteRangeWindow::new(start.max(0.0) as u64, len.max(1.0) as u64)
                    .ok_or_else(|| JsValue::from_str("Invalid byte range"))?;
                let kp = QecpSigningKeypair::from_domain_label(
                    QecpSignatureAlg::Ed25519MlDsa65,
                    "webizen-wasm-mirror-failover",
                )
                .map_err(|e| JsValue::from_str(&e))?;
                let mirrors: Vec<MirrorDirectoryEntry> = mirrors_csv
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .enumerate()
                    .map(|(i, base)| MirrorDirectoryEntry {
                        mirror_id: format!("wasm-mirror-{i}"),
                        base_url: base.to_string(),
                        namespaces: vec!["/intenteco/".into(), "/poiesis/".into(), "/humancentrichealth/".into()],
                        priority: (i as u16 + 1) * 10,
                        bioregion_code: SE_AUSTRALIA_BIOREGION_CODE,
                        healpix_order: 4,
                        healpix_pixel: 100 + i as u64,
                        supports_http_206_range: true,
                        corp_cross_origin: true,
                        coep_compatible: true,
                    })
                    .collect();
                let payload = MirrorDirectoryPayload {
                    schema: "webizen.federation-mirrors/v1".into(),
                    directory_id: "wasm-live-failover".into(),
                    issued_at_unix: 1_798_360_000,
                    catalog_q42_sha256: VerifiedSha256::compute(logical_path.as_bytes()),
                    mirrors,
                };
                let signed = SignedMirrorDirectory::sign(payload, "did:q42:steward:webizen-au", &kp)
                    .map_err(|e| JsValue::from_str(&e))?;
                let visitor = CbUsriCellTag::try_derive_bioregion(SE_AUSTRALIA_BIOREGION_CODE, 4, 100)
                    .map_err(|e| JsValue::from_str(&format!("{e:?}")))?;
                let mut health = MirrorHealthTracker::new();
                let (mirror_id, bytes) =
                    fetch_range_with_mirror_failover(&signed, &logical_path, win_range, visitor, &mut health)
                        .await
                        .map_err(|e| JsValue::from_str(&e))?;
                if health.failover_count() > 0 {
                    mark_federated_mirror_degraded("wasm-mirror-0");
                }
                let sha_hex = VerifiedSha256::compute(&bytes).to_hex();
                let slug = logical_path
                    .split('/')
                    .nth(2)
                    .unwrap_or("federated-hmc");
                record_hmc_range_transfer(slug, bytes.len() as u64, 0, 1, &mirror_id, false);
                let res = json!({
                    "ok": true,
                    "mirror_id": mirror_id,
                    "bytes": bytes.len(),
                    "sha256": sha_hex,
                    "failover_count": health.failover_count(),
                    "telemetry": federation_telemetry_snapshot(),
                });
                js_sys::JSON::parse(&res.to_string()).map_err(|_| JsValue::from_str("JSON parse failed"))
            })
        },
    ) as Box<dyn FnMut(String, f64, f64, String) -> js_sys::Promise>);
    let _ = js_sys::Reflect::set(
        &win,
        &JsValue::from_str("__webizenFederationFetchRange"),
        fetch_cb.as_ref(),
    );
    fetch_cb.forget();
}
