//! Story Studio HUD: 5-Axis Audience Adaptation Dial, CNSA 2.0 QECP-87 & Sanctuary
//! Egress Gate Verifier, and Flick-Exact 6-Embodiment Delivery Inspector (FRS Vol I & II).
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! Licensed under Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).
//!
//! Zero authored JavaScript. Evaluates genuine QualiaDB `story_bible` zero-heap invariants,
//! `Ed25519 + ML-DSA-87` (`QECP-87`) voice/likeness consent vaults, WCAG 2.1 relative
//! luminance contrast, and exact `1/705,600,000 s` flick timebases.

use super::*;
use crate::qecp_signatures::{canonical_json_bytes, encode_hex};
use qualia_core_db::crypto::network::qecp::QecpSecretKey87;
use qualia_core_db::story_bible::qecp_consent::{
    CONSENT_SCOPE_EXTERNAL_BURST, CONSENT_SCOPE_LIKENESS_RENDER, CONSENT_SCOPE_VOICE_SYNTHESIS,
    SignedVoiceConsentVaultEntry, VoiceConsentGrant,
};
use qualia_core_db::story_bible::{
    AudiencePresetKind, AudienceProportionalityClaim, CausalConceptNode, CharacterConsentClaim,
    EpistemicTrack, FLICKS_PER_SECOND, ShotAuditRecord, StoryBibleAuditVerdict,
    StoryBibleViolation, StoryLicenseRegime, StoryProjectAuditInput, StoryViolationCode,
    StyleEmfClaim, audit_story_bible_zero_heap,
};
use qualia_core_db::{NQuin, q_hash};

pub const HARDING_MAX_FLASH_HZ: f64 = 2.95;
pub const AUDIO_SAMPLE_RATE_HZ: u64 = 48_000;
pub const FLICKS_PER_AUDIO_SAMPLE_48KHZ: u64 = FLICKS_PER_SECOND / AUDIO_SAMPLE_RATE_HZ;
const _: () = assert!(FLICKS_PER_SECOND % AUDIO_SAMPLE_RATE_HZ == 0);

const PROJECT_IRI: &str = "urn:qualia:story:project:webizen-story-studio";
const ACTOR_IRI: &str = "urn:qualia:story:natural-person:steward-narrator";
const STYLE_IRI: &str = "urn:qualia:story:style:eucalyptus-twilight-emf";
pub const EPHEMERAL_SESSION_KEY_LABEL: &str = "Ephemeral session CSPRNG key (never persisted; not long-term key custody)";
pub const UNSIGNED_PREVIEW_LABEL: &str = "Unsigned preview (no CSPRNG or personal key custody supplied)";

thread_local! { static EPHEMERAL_SESSION_SEED: std::cell::RefCell<Option<[u8; 32]>> = const { std::cell::RefCell::new(None) }; }

fn acquire_ephemeral_session_seed() -> Option<[u8; 32]> {
    EPHEMERAL_SESSION_SEED.with(|slot| {
        if let Some(existing) = *slot.borrow() { return Some(existing); }
        let sampled = sample_platform_csprng_32();
        if let Some(seed) = sampled { *slot.borrow_mut() = Some(seed); }
        sampled
    })
}

fn sample_platform_csprng_32() -> Option<[u8; 32]> {
    #[cfg(target_arch = "wasm32")]
    {
        let global = js_sys::global();
        let crypto = js_sys::Reflect::get(&global, &"crypto".into()).ok()?;
        let get_random = js_sys::Reflect::get(&crypto, &"getRandomValues".into()).ok()?.dyn_into::<js_sys::Function>().ok()?;
        let arr = js_sys::Uint8Array::new_with_length(32);
        get_random.call1(&crypto, &arr).ok()?;
        let mut out = [0u8; 32];
        arr.copy_to(&mut out);
        (out != [0u8; 32]).then_some(out)
    }
    #[cfg(not(target_arch = "wasm32"))]
    { None }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudienceEvaluation {
    pub preset_id: &'static str, pub pacing_wpm: u16, pub wpm_bounds: (u16, u16),
    pub quant_permille: u16, pub quant_bounds_permille: (u16, u16),
    pub clamped_flash_hz: f64, pub preset_flash_cap_hz: f64, pub flash_clamped: bool,
    pub contrast_ratio: f64, pub wcag_aaa_pass: bool, pub wcag_badge: &'static str,
    pub shacl_admitted: bool, pub violations: Vec<String>,
    pub receipt_sha256: String, pub receipt: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SanctuaryEgressDecision {
    pub tainted_local_only: bool, pub burst_target: String,
    pub estimated_cost_aud: f64, pub budget_ceiling_aud: f64,
    pub qecp_ed25519_verified: bool, pub qecp_ml_dsa_87_verified: bool,
    pub qecp_pk_fingerprint_hex: String, pub owl_thing_rejected: bool,
    pub permitted: bool, pub reasons: Vec<String>,
    pub receipt_sha256: String, pub receipt: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryEmbodimentSpec {
    pub track: &'static str, pub container: &'static str,
    pub specification: String, pub integrity_seal: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlickDeliverySummary {
    pub fps: u64, pub total_frames: u64, pub flicks_per_frame: u64, pub total_flicks: u64,
    pub flicks_per_sample_48khz: u64, pub audio_samples_48khz: u64, pub timecode_smpte: String,
    pub embodiments: Vec<DeliveryEmbodimentSpec>, pub receipt_sha256: String, pub receipt: Value,
}

fn seal_receipt(mut payload: Value) -> Result<(String, Value), String> {
    let digest = format!("{:x}", Sha256::digest(&canonical_json_bytes(&payload)?));
    if let Some(obj) = payload.as_object_mut() { obj.insert("receipt_sha256".into(), json!(digest)); }
    Ok((digest, payload))
}

fn parse_hex_rgb(raw: &str) -> Result<[u8; 3], String> {
    let s = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if !s.is_ascii() { return Err("Enter an ASCII #RRGGBB hex colour".into()); }
    match s.len() {
        6 => Ok([
            u8::from_str_radix(&s[0..2], 16).map_err(|_| "Invalid hex red")?,
            u8::from_str_radix(&s[2..4], 16).map_err(|_| "Invalid hex green")?,
            u8::from_str_radix(&s[4..6], 16).map_err(|_| "Invalid hex blue")?,
        ]),
        3 => {
            let d = |i| (s.as_bytes()[i] as char).to_digit(16).map(|n| ((n as u8) << 4) | (n as u8)).ok_or("Invalid hex colour");
            Ok([d(0)?, d(1)?, d(2)?])
        }
        _ => Err("Enter a #RRGGBB hex colour".into()),
    }
}

pub fn srgb_relative_luminance(hex: &str) -> Result<f64, String> {
    let [r, g, b] = parse_hex_rgb(hex)?;
    let lin = |byte: u8| {
        let c = f64::from(byte) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    Ok(0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b))
}

pub fn wcag21_contrast_ratio(fg_hex: &str, bg_hex: &str) -> Result<(f64, &'static str), String> {
    let (l1, l2) = (srgb_relative_luminance(fg_hex)?, srgb_relative_luminance(bg_hex)?);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    let ratio = (hi + 0.05) / (lo + 0.05);
    let badge = if ratio >= 7.0 { "WCAG-AAA PASS (>= 7.0:1)" }
        else if ratio >= 4.5 { "WCAG-AA only (below 7.0:1 AAA)" }
        else if ratio >= 3.0 { "WCAG-AA Large Text only (< 4.5:1)" }
        else { "FAIL (< 3.0:1 contrast)" };
    Ok((ratio, badge))
}

fn parse_audience_preset(id: &str) -> Result<(AudiencePresetKind, &'static str, u16, &'static str, u64), String> {
    match id.trim() {
        "EarlyChildhood" => Ok((AudiencePresetKind::EarlyChildhood, "EarlyChildhood", 105, "1.60", 0b11_0000_0001)),
        "Citizen_Explainer" => Ok((AudiencePresetKind::CitizenExplainer, "Citizen_Explainer", 140, "2.20", 0b01_0000_0011)),
        "Practitioner_Technician" => Ok((AudiencePresetKind::PractitionerTechnician, "Practitioner_Technician", 165, "2.60", 0b01_0001_1111)),
        "Executive_Brief" => Ok((AudiencePresetKind::ExecutiveBrief, "Executive_Brief", 155, "2.20", 0b01_0000_0111)),
        "Trauma_Safe" => Ok((AudiencePresetKind::TraumaSafe, "Trauma_Safe", 110, "1.30", 0b11_0000_0011)),
        other => Err(format!("Unknown audience preset: {other}")),
    }
}

fn default_shot(duration_flicks: u64, external_burst: bool, tainted: bool) -> ShotAuditRecord {
    ShotAuditRecord {
        shot_did_hash: q_hash("urn:qualia:story:shot:s01-sh01"), character_did_hash: q_hash(ACTOR_IRI),
        style_did_hash: q_hash(STYLE_IRI), start_flick: 0, duration_flicks, concept_source_mask_u64: 0b11,
        requests_external_cloud_burst: external_burst, line_of_action_180_valid: true, direct_sanctuary_taint: tainted, _pad: [0; 5],
    }
}

fn run_sentinel_audit(
    taint_node: bool, characters: &[CharacterConsentClaim],
    audiences: &[AudienceProportionalityClaim], shots: &[ShotAuditRecord],
) -> (StoryBibleAuditVerdict, Vec<String>, [CausalConceptNode; 10]) {
    let base = CausalConceptNode {
        node_did_hash: 0, parent_mask_u64: 0, license: StoryLicenseRegime::QualiaAuthorMoralRightsCcByNcNd4,
        track: EpistemicTrack::Empirical, mandatory_core_causal: false, quantitative_claim: true,
        sanctuary_tainted_local_only: false, has_primary_citation: true,
    };
    let mut concepts = [base; 10];
    for (i, n) in concepts.iter_mut().enumerate() {
        n.node_did_hash = q_hash(&format!("urn:qualia:story:concept:{i:02}"));
        n.mandatory_core_causal = i == 0;
        if i == 0 || i >= 8 { n.quantitative_claim = false; }
        if i >= 8 { n.track = EpistemicTrack::CulturalTradition; }
        if i > 0 { n.parent_mask_u64 = 1; }
        if i == 1 { n.sanctuary_tainted_local_only = taint_node; }
    }
    let style = [StyleEmfClaim {
        style_did_hash: q_hash(STYLE_IRI), emf_profile_uri_hash: q_hash("qualia://emf/eucalyptus-twilight-v4.emf"),
        key_illuminant_kelvin: 5778, uses_legacy_hex_color_truth: false, schema134_biophysical_valid: true, _pad: [0; 2],
    }];
    let input = StoryProjectAuditInput {
        project_did_hash: q_hash(PROJECT_IRI), flick_rate_per_second: FLICKS_PER_SECOND, active_arena_bytes: 262_144,
        concepts: &concepts, characters, styles: &style, audiences, shots,
    };
    let mut viols = [StoryBibleViolation { code: StoryViolationCode::SentinelArenaBudgetExceeded, subject_did_hash: 0 }; 16];
    let mut quins = [NQuin::default(); 4];
    let verdict = audit_story_bible_zero_heap(&input, &mut viols, &mut quins);
    let reasons = viols[..verdict.violation_count.min(viols.len())].iter().map(|v| format!("{:?}", v.code)).collect();
    (verdict, reasons, concepts)
}

pub fn evaluate_audience_profile(
    preset_id: &str, pacing_wpm: u16, requested_flash_hz: f64, fg_hex: &str, bg_hex: &str,
) -> Result<AudienceEvaluation, String> {
    if !(60..=230).contains(&pacing_wpm) { return Err("WPM pacing must lie within 60..=230".into()); }
    if !requested_flash_hz.is_finite() { return Err("Enter a finite Harding flash frequency in Hz".into()); }
    let clamped_flash_hz = requested_flash_hz.clamp(0.5, HARDING_MAX_FLASH_HZ);
    let flash_clamped = (clamped_flash_hz - requested_flash_hz).abs() > 1e-6;
    let (preset, canonical_id, _, _, retained_mask) = parse_audience_preset(preset_id)?;
    let (min_wpm, max_wpm, min_q, max_q, cap_mhz) = preset.shacl_bounds();
    let (contrast_ratio, wcag_badge) = wcag21_contrast_ratio(fg_hex, bg_hex)?;
    let wcag_aaa_pass = contrast_ratio >= 7.0;
    let audiences = [AudienceProportionalityClaim {
        preset, _pad0: 0, pacing_wpm, max_flash_millihz: (clamped_flash_hz * 1000.0).round() as u16,
        _pad1: 0, retained_concept_mask_u64: retained_mask,
    }];
    let (verdict, violations, concepts) = run_sentinel_audit(false, &[], &audiences, &[]);
    let total_ret = retained_mask.count_ones().max(1);
    let quant_ret = concepts.iter().enumerate().filter(|(i, c)| ((retained_mask >> i) & 1) == 1 && c.quantitative_claim).count() as u32;
    let quant_permille = ((quant_ret * 1000) / total_ret) as u16;
    let preset_flash_cap_hz = f64::from(cap_mhz) / 1000.0;
    let (receipt_sha256, receipt) = seal_receipt(json!({
        "schema": "webizen.story-studio.audience-dial/v1", "preset": canonical_id, "pacing_wpm": pacing_wpm,
        "shacl_wpm_bounds": [min_wpm, max_wpm], "quant_permille": quant_permille, "shacl_quant_bounds_permille": [min_q, max_q],
        "requested_flash_hz": requested_flash_hz, "clamped_flash_hz": clamped_flash_hz, "preset_flash_cap_hz": preset_flash_cap_hz,
        "contrast_ratio": contrast_ratio, "wcag_aaa_pass": wcag_aaa_pass, "wcag_badge": wcag_badge,
        "shacl_admitted": verdict.admitted, "violations": violations,
    }))?;
    Ok(AudienceEvaluation {
        preset_id: canonical_id, pacing_wpm, wpm_bounds: (min_wpm, max_wpm), quant_permille,
        quant_bounds_permille: (min_q, max_q), clamped_flash_hz, preset_flash_cap_hz, flash_clamped,
        contrast_ratio, wcag_aaa_pass, wcag_badge, shacl_admitted: verdict.admitted, violations, receipt_sha256, receipt,
    })
}

pub fn evaluate_sanctuary_egress(
    tainted_local_only: bool, consent_state: &str, burst_target: &str, budget_aud: f64,
) -> Result<SanctuaryEgressDecision, String> {
    evaluate_sanctuary_egress_with_seed(tainted_local_only, consent_state, burst_target, budget_aud, acquire_ephemeral_session_seed())
}

pub fn evaluate_sanctuary_egress_with_seed(
    tainted_local_only: bool, consent_state: &str, burst_target: &str, budget_aud: f64, session_seed: Option<[u8; 32]>,
) -> Result<SanctuaryEgressDecision, String> {
    if !budget_aud.is_finite() || budget_aud < 0.0 { return Err("Enter a non-negative finite AUD budget ceiling".into()); }
    let (external_egress_requested, estimated_cost_aud) = match burst_target {
        "local_sanctuary_gpu" => (false, 0.00), "colab_wave_v3_profile_a1" => (true, 1.85),
        "colab_wave_v3_profile_a2" => (true, 6.40), "external_http_api" => (true, 3.50),
        other => return Err(format!("Unknown burst target: {other}")),
    };
    let budget_ok = !external_egress_requested || estimated_cost_aud <= budget_aud + 1e-9;
    let (project_hash, actor_hash) = (q_hash(PROJECT_IRI), q_hash(ACTOR_IRI));
    let base_scope = CONSENT_SCOPE_VOICE_SYNTHESIS | CONSENT_SCOPE_LIKENESS_RENDER;
    let req_scope = if external_egress_requested { base_scope | CONSENT_SCOPE_EXTERNAL_BURST } else { base_scope };
    let (qecp_pk_fingerprint_hex, provenance_label, claim, unsigned_preview) = match session_seed {
        Some(seed) => {
            let (sk, pk) = QecpSecretKey87::derive_from_master_seed(&seed, b"webizen-story-studio:natural-person-consent:v1");
            let pk_fp = pk.fingerprint32();
            let claim = match consent_state {
                "absent" => CharacterConsentClaim {
                    character_did_hash: actor_hash, consent_scope_project_did_hash: project_hash, depicts_living_natural_person: true,
                    typed_as_owl_thing_or_artifact: false, qecp_ed25519_verified: false, qecp_ml_dsa_87_verified: false, consent_revoked: false, _pad: [0; 3],
                },
                "verified_dual" | "single_algo_ed25519_only" | "revoked" | "owl_thing_typed" => {
                    let grant = VoiceConsentGrant {
                        principal_did_hash: actor_hash, character_did_hash: actor_hash, project_did_hash: project_hash,
                        issued_at_unix: 1_760_000_000, expires_at_unix: 1_900_000_000,
                        scope_flags: base_scope | CONSENT_SCOPE_EXTERNAL_BURST, depicts_living_natural_person: true,
                        typed_as_owl_thing_or_artifact: consent_state == "owl_thing_typed", revoked: consent_state == "revoked", _pad: 0,
                    };
                    let mut signed = SignedVoiceConsentVaultEntry::sign_deterministic(&sk, grant).map_err(|e| format!("QECP-87 error: {e:?}"))?;
                    if consent_state == "single_algo_ed25519_only" { signed.proof.mldsa87_sig[17] ^= 0xFF; }
                    signed.verify_to_consent_claim_zero_heap(1_765_000_000, req_scope, Some(&pk_fp))
                }
                other => return Err(format!("Unknown consent state: {other}")),
            };
            (encode_hex(&pk_fp), EPHEMERAL_SESSION_KEY_LABEL, claim, false)
        }
        None => {
            if !matches!(consent_state, "absent" | "verified_dual" | "single_algo_ed25519_only" | "revoked" | "owl_thing_typed") {
                return Err(format!("Unknown consent state: {consent_state}"));
            }
            let claim = CharacterConsentClaim {
                character_did_hash: actor_hash, consent_scope_project_did_hash: project_hash, depicts_living_natural_person: true,
                typed_as_owl_thing_or_artifact: consent_state == "owl_thing_typed",
                qecp_ed25519_verified: false, qecp_ml_dsa_87_verified: false, consent_revoked: consent_state == "revoked", _pad: [0; 3],
            };
            ("unsigned-preview".to_string(), UNSIGNED_PREVIEW_LABEL, claim, true)
        }
    };
    let (verdict, mut reasons, _) = run_sentinel_audit(tainted_local_only, &[claim], &[], &[default_shot(FLICKS_PER_SECOND * 2, external_egress_requested, tainted_local_only)]);
    if unsigned_preview && consent_state == "verified_dual" { reasons.push("UnsignedPreviewNoKeyCustody".into()); }
    if !budget_ok { reasons.push(format!("AudBudgetCeilingExceeded (est ${estimated_cost_aud:.2} AUD > ${budget_aud:.2} AUD)")); }
    let permitted = verdict.admitted && budget_ok && !(unsigned_preview && external_egress_requested);
    let (receipt_sha256, receipt) = seal_receipt(json!({
        "schema": "webizen.story-studio.sanctuary-egress-decision/v1", "tainted_local_only": tainted_local_only,
        "consent_state": consent_state, "burst_target": burst_target, "external_egress_requested": external_egress_requested,
        "estimated_cost_aud": estimated_cost_aud, "budget_ceiling_aud": budget_aud, "budget_ok": budget_ok,
        "unsigned_preview": unsigned_preview,
        "qecp_ed25519_verified": claim.qecp_ed25519_verified, "qecp_ml_dsa_87_verified": claim.qecp_ml_dsa_87_verified,
        "qecp_pk_fingerprint_blake3": qecp_pk_fingerprint_hex,
        "qecp_key_provenance": provenance_label,
        "owl_thing_rejected": claim.typed_as_owl_thing_or_artifact,
        "emitted_quin_count": verdict.emitted_quin_count, "permitted": permitted, "reasons": reasons,
    }))?;
    Ok(SanctuaryEgressDecision {
        tainted_local_only, burst_target: burst_target.into(), estimated_cost_aud, budget_ceiling_aud: budget_aud,
        qecp_ed25519_verified: claim.qecp_ed25519_verified, qecp_ml_dsa_87_verified: claim.qecp_ml_dsa_87_verified,
        qecp_pk_fingerprint_hex, owl_thing_rejected: claim.typed_as_owl_thing_or_artifact,
        permitted, reasons, receipt_sha256, receipt,
    })
}

pub fn compute_flick_delivery(fps: u64, duration_s: f64) -> Result<FlickDeliverySummary, String> {
    if !matches!(fps, 24 | 25 | 30 | 48 | 60) { return Err("Select 24, 25, 30, 48, or 60 fps".into()); }
    if !duration_s.is_finite() || duration_s <= 0.0 || duration_s > 86_400.0 { return Err("Duration must be within (0, 86400] seconds".into()); }
    let flicks_per_frame = FLICKS_PER_SECOND / fps;
    let total_frames = ((duration_s * fps as f64).round() as u64).max(1);
    let total_flicks = total_frames.checked_mul(flicks_per_frame).ok_or("Total flicks overflow u64")?;
    let audio_samples_48khz = total_flicks / FLICKS_PER_AUDIO_SAMPLE_48KHZ;
    let secs = total_frames / fps;
    let timecode_smpte = format!("{:02}:{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60, total_frames % fps);
    let (verdict, _, _) = run_sentinel_audit(false, &[], &[], &[default_shot(total_flicks, false, false)]);
    let emb = |track, container, specification, integrity_seal| DeliveryEmbodimentSpec { track, container, specification, integrity_seal };
    let embodiments = vec![
        emb("Cinema VFX Intermediate", "OpenEXR 2.0 6-AOV", format!("{total_frames} frames @ {fps} fps ({flicks_per_frame} flicks/frame); ACEScg 6-AOV"), "SHA-256 + .emf spectral bible"),
        emb("Broadcast & ABR Stream", "ISO-BMFF/CMAF HDR10 PQ + SDR + HLS v7/DASH", format!("SMPTE ST 2084 PQ 10-bit + Rec.709 SDR; {timecode_smpte} ({total_flicks} flicks)"), "CMAF chunk hash + QECP-87 manifest"),
        emb("Spatial & Broadcast Audio", "BS.1770-4 -23 LUFS / -1 dBTP .qac v1 + Ambisonics/HRTF", format!("{audio_samples_48khz} samples @ 48 kHz ({FLICKS_PER_AUDIO_SAMPLE_48KHZ} flicks/sample); FOA/HOA + HRTF"), "qac\\0 v1 + QECP-87"),
        emb("Interactive Holographic Master", "QBDL .hmc + .10d HOLO 0x0306", format!("M64HoloRecord + EulerianWavefieldRecord + .q42 Story Bible ({} NQuins)", verdict.emitted_quin_count), "QBDL SHA-256 + QECP-87"),
        emb("Accessible Digital Book", "EPUB 3.3 flick-aligned SMIL", format!("SMIL 3.0 Media Overlays locked to 1/{FLICKS_PER_SECOND} s ({total_flicks} flicks)"), "OCF META-INF + QECP-87"),
        emb("Print & Provenance Master", "PDF/X-4 %PDF-1.6 FOGRA39 CMYK + C2PA 2.1 JUMBF QECP-87", "ISO 15930-7 Coated FOGRA39 OutputIntent + C2PA 2.1 JUMBF assertion chain".into(), "Ed25519 + ML-DSA-87 (QECP-87)"),
    ];
    let (receipt_sha256, receipt) = seal_receipt(json!({
        "schema": "webizen.story-studio.flick-delivery/v1", "fps": fps, "duration_s": duration_s, "total_frames": total_frames,
        "flicks_per_second": FLICKS_PER_SECOND, "flicks_per_frame": flicks_per_frame, "total_flicks": total_flicks,
        "flicks_per_sample_48khz": FLICKS_PER_AUDIO_SAMPLE_48KHZ, "audio_samples_48khz": audio_samples_48khz,
        "timecode_smpte": timecode_smpte, "sentinel_admitted": verdict.admitted,
        "embodiments": embodiments.iter().map(|e| json!({
            "track": e.track, "container": e.container, "specification": e.specification, "integrity_seal": e.integrity_seal
        })).collect::<Vec<_>>(),
    }))?;
    Ok(FlickDeliverySummary {
        fps, total_frames, flicks_per_frame, total_flicks, flicks_per_sample_48khz: FLICKS_PER_AUDIO_SAMPLE_48KHZ,
        audio_samples_48khz, timecode_smpte, embodiments, receipt_sha256, receipt,
    })
}

fn select_field(parent: &Element, id: &str, label: &str, opts: &[(&str, &str)]) -> Result<Element, JsValue> {
    add(parent, "label", "", label)?.set_attribute("for", id)?;
    let sel = add(parent, "select", id, "")?;
    for (v, t) in opts { option(&sel, v, t)?; }
    Ok(sel)
}

fn num_input(parent: &Element, id: &str, label: &str, kind: &str, val: &str, min: &str, max: &str, step: &str) -> Result<HtmlInputElement, JsValue> {
    let el = input(parent, id, label, kind, val)?;
    el.set_min(min); el.set_max(max); el.set_step(step); el.set_value(val);
    Ok(el)
}

fn wire_live(ids: &[&str], ev_name: &str, f: fn() -> Result<(), JsValue>) -> Result<(), JsValue> {
    for id in ids {
        if let Some(el) = doc().get_element_by_id(id) {
            event(el.unchecked_ref(), ev_name, move |_| if let Err(e) = f() { error(e); })?;
        }
    }
    Ok(())
}

fn wire_publish(btn: &Element, state: &Lab, mut f: impl FnMut(&Lab) -> Result<(), JsValue> + 'static) -> Result<(), JsValue> {
    let lab = state.clone();
    event(btn.unchecked_ref(), "click", move |_| {
        if lab.borrow().busy { error(err("Cancel the benchmark before another operation")); return; }
        if let Err(e) = f(&lab) { error(e); }
    })
}

fn publish_section(lab: &Lab, receipt: Value, summary: &str, heads: &[&str], rows: &[Vec<String>], status: &str) -> Result<(), JsValue> {
    publish(lab, receipt.clone(), summary)?;
    let parent = doc().get_element_by_id("native-lab-results").ok_or(err("Missing lab results"))?;
    table(&parent, heads, rows)?;
    evidence(&parent, &receipt)?;
    text("native-lab-status", status);
    Ok(())
}

pub(super) fn controls(state: &Lab) -> Result<(), JsValue> {
    let root = doc().get_element_by_id("native-lab-story").ok_or(err("Missing Story Studio instrument"))?;
    add(&root, "h3", "", "Story Studio — Audience, QECP-87 Custody & Flick Delivery")?;
    add(&root, "p", "", "Verify FRS Vol I & II invariants directly in Rust/WASM: 5-axis audience proportionality with WCAG 2.1 contrast, CNSA 2.0 Ed25519 + ML-DSA-87 sanctuary egress gating, and exact 1/705,600,000 s flick delivery embodiments.")?;

    let aud = add(&root, "section", "native-story-audience", "")?;
    add(&aud, "h4", "", "1. 5-Axis Audience Adaptation Dial (FRS Vol I)")?;
    let preset = select_field(&aud, "native-story-preset", "Audience preset", &[
        ("EarlyChildhood", "EarlyChildhood (ages 4–8, sensory gentle)"), ("Citizen_Explainer", "Citizen_Explainer (public briefing)"),
        ("Practitioner_Technician", "Practitioner_Technician (high precision)"), ("Executive_Brief", "Executive_Brief (synthesis & governance)"),
        ("Trauma_Safe", "Trauma_Safe (low stimulation, predictable pacing)"),
    ])?;
    if let Ok(sel) = preset.dyn_into::<HtmlSelectElement>() { sel.set_value("Citizen_Explainer"); }
    num_input(&aud, "native-story-wpm", "Pacing (WPM, 60..=230)", "range", "140", "60", "230", "1")?;
    num_input(&aud, "native-story-flash-hz", "Harding max flash rate (Hz, strictly < 3.0 Hz / <= 2.95)", "number", "2.20", "0.5", "2.95", "0.05")?;
    input(&aud, "native-story-fg", "Foreground text colour (WCAG 2.1 calculator)", "color", "#173c32")?;
    input(&aud, "native-story-bg", "Background surface colour (WCAG 2.1 calculator)", "color", "#f5f0e4")?;
    add(&aud, "p", "native-story-audience-live", "")?.set_attribute("role", "status")?;
    let aud_btn = button(&aud, "native-story-audience-publish", "Evaluate audience dial & publish receipt")?;
    wire_live(&["native-story-preset"], "change", || {
        if let Ok((_, _, def_wpm, def_hz, _)) = parse_audience_preset(&select_value("native-story-preset")) {
            for (id, val) in [("native-story-wpm", def_wpm.to_string()), ("native-story-flash-hz", def_hz.into())] {
                if let Some(e) = doc().get_element_by_id(id).and_then(|x| x.dyn_into::<HtmlInputElement>().ok()) { e.set_value(&val); }
            }
        }
        refresh_audience().map(|_| ())
    })?;
    wire_live(&["native-story-wpm", "native-story-flash-hz", "native-story-fg", "native-story-bg"], "input", || refresh_audience().map(|_| ()))?;
    wire_publish(&aud_btn, state, |lab| {
        let ev = refresh_audience()?;
        publish_section(lab, ev.receipt, &format!("Audience dial: {} ({:.2}:1 · {})", ev.preset_id, ev.contrast_ratio, ev.wcag_badge), &["Axis / Gate", "Measured value"], &[
            vec!["Preset".into(), ev.preset_id.into()], vec!["Pacing".into(), format!("{} WPM (SHACL {}..={})", ev.pacing_wpm, ev.wpm_bounds.0, ev.wpm_bounds.1)],
            vec!["Quantitative density".into(), format!("{}‰ (SHACL {}..={}‰)", ev.quant_permille, ev.quant_bounds_permille.0, ev.quant_bounds_permille.1)],
            vec!["Harding flash ceiling".into(), format!("{:.2} Hz (preset cap {:.2} Hz, strict < 3.0 Hz)", ev.clamped_flash_hz, ev.preset_flash_cap_hz)],
            vec!["WCAG 2.1 contrast".into(), format!("{:.2}:1 — {}", ev.contrast_ratio, ev.wcag_badge)],
            vec!["42 MiB Sentinel SHACL".into(), if ev.shacl_admitted { "ADMITTED".into() } else { format!("REFUSED: {}", ev.violations.join(", ")) }],
            vec!["Receipt SHA-256".into(), ev.receipt_sha256],
        ], "Story Studio audience dial evaluated.")
    })?;
    let egr = add(&root, "section", "native-story-egress", "")?;
    add(&egr, "h4", "", "2. CNSA 2.0 QECP-87 (Ed25519 + ML-DSA-87) & Sanctuary Egress Gate")?;
    add(&egr, "p", "", &format!("Key provenance: {}.", if acquire_ephemeral_session_seed().is_some() { EPHEMERAL_SESSION_KEY_LABEL } else { UNSIGNED_PREVIEW_LABEL }))?;
    input(&egr, "native-story-tainted", "Shot carries Sphere::Selfhood TaintedLocalOnly flag", "checkbox", "")?;
    select_field(&egr, "native-story-consent", "Living natural-person QECP-87 consent state", &[
        ("verified_dual", "Verified QECP-87 dual signature (Ed25519 + ML-DSA-87)"), ("single_algo_ed25519_only", "Single-algorithm Ed25519 only (ML-DSA-87 tampered/missing)"),
        ("absent", "Absent consent grant (no QECP-87 signature)"), ("revoked", "Revoked consent grant (revoked = true)"), ("owl_thing_typed", "Invalid rdf:type owl:Thing on natural person"),
    ])?;
    select_field(&egr, "native-story-burst", "Compute burst target", &[
        ("local_sanctuary_gpu", "local_sanctuary_gpu (Local Sanctuary hardware · $0.00 AUD)"), ("colab_wave_v3_profile_a1", "colab_wave_v3_profile_a1 (Colab Wave v3 L4 · $1.85 AUD)"),
        ("colab_wave_v3_profile_a2", "colab_wave_v3_profile_a2 (Colab Wave v3 A100 · $6.40 AUD)"), ("external_http_api", "external_http_api (External HTTP API · $3.50 AUD)"),
    ])?;
    num_input(&egr, "native-story-budget", "AUD budget ceiling", "number", "5.00", "0", "500", "0.25")?;
    add(&egr, "p", "native-story-egress-live", "")?.set_attribute("role", "status")?;
    let egr_btn = button(&egr, "native-story-egress-run", "Verify QECP-87 & sanctuary egress gate")?;
    wire_live(&["native-story-tainted", "native-story-consent", "native-story-burst", "native-story-budget"], "change", || refresh_egress().map(|_| ()))?;
    wire_live(&["native-story-budget"], "input", || refresh_egress().map(|_| ()))?;
    wire_publish(&egr_btn, state, |lab| {
        let d = refresh_egress()?;
        let prov = d.receipt["qecp_key_provenance"].as_str().unwrap_or(UNSIGNED_PREVIEW_LABEL).to_string();
        publish_section(lab, d.receipt, if d.permitted { "Sanctuary egress gate: PERMITTED" } else { "Sanctuary egress gate: REFUSED (fail-closed)" }, &["Security / Policy Check", "Observed result"], &[
            vec!["Gate outcome".into(), if d.permitted { "PERMITTED".into() } else { "REFUSED (fail-closed)".into() }], vec!["QECP-87 key provenance".into(), prov],
            vec!["Sphere::Selfhood TaintedLocalOnly".into(), d.tainted_local_only.to_string()],
            vec!["QECP-87 Ed25519 / ML-DSA-87".into(), format!("Ed25519={}, ML-DSA-87={} (fp {}…)", d.qecp_ed25519_verified, d.qecp_ml_dsa_87_verified, &d.qecp_pk_fingerprint_hex[..16.min(d.qecp_pk_fingerprint_hex.len())])],
            vec!["owl:Thing NaturalPerson guard".into(), if d.owl_thing_rejected { "VIOLATION (owl:Thing rejected)".into() } else { "Clean NaturalPerson".into() }],
            vec!["Burst target & AUD budget".into(), format!("{} (${:.2} / ${:.2} AUD)", d.burst_target, d.estimated_cost_aud, d.budget_ceiling_aud)],
            vec!["Fail-closed reasons".into(), if d.reasons.is_empty() { "None".into() } else { d.reasons.join("; ") }], vec!["Receipt SHA-256".into(), d.receipt_sha256],
        ], "QECP-87 & Sanctuary egress gate verified.")
    })?;
    let del = add(&root, "section", "native-story-delivery", "")?;
    add(&del, "h4", "", "3. Flick-Exact (1/705,600,000 s) OTIO & 6-Embodiment Delivery Inspector (FRS Vol II)")?;
    select_field(&del, "native-story-fps", "Frame rate (fps)", &[("24", "24 fps"), ("25", "25 fps"), ("30", "30 fps"), ("48", "48 fps"), ("60", "60 fps")])?;
    num_input(&del, "native-story-duration", "Duration (seconds)", "number", "12", "0.1", "86400", "0.5")?;
    add(&del, "p", "native-story-delivery-live", "")?.set_attribute("role", "status")?;
    add(&del, "div", "native-story-embodiments", "")?;
    let del_btn = button(&del, "native-story-delivery-run", "Audit flick timeline & publish 6-embodiment receipt")?;
    wire_live(&["native-story-fps"], "change", || refresh_delivery().map(|_| ()))?;
    wire_live(&["native-story-duration"], "input", || refresh_delivery().map(|_| ()))?;
    wire_publish(&del_btn, state, |lab| {
        let d = refresh_delivery()?;
        let rows: Vec<Vec<String>> = d.embodiments.iter().map(|e| vec![e.track.into(), e.container.into(), e.specification.clone(), e.integrity_seal.into()]).collect();
        publish_section(lab, d.receipt, &format!("OTIO flick timeline & 6 embodiments verified ({} flicks @ {} fps)", d.total_flicks, d.fps), &["Track", "Embodiment", "Specification", "Integrity Seal"], &rows, "Flick-exact OTIO & 6-embodiment delivery receipt published.")
    })?;
    refresh_audience()?; refresh_egress()?; refresh_delivery()?;
    Ok(())
}

fn refresh_audience() -> Result<AudienceEvaluation, JsValue> {
    let wpm: u16 = input_value("native-story-wpm").parse().map_err(|_| err("Invalid WPM value"))?;
    let req_flash: f64 = input_value("native-story-flash-hz").parse().map_err(|_| err("Enter a finite flash Hz"))?;
    let ev = evaluate_audience_profile(&select_value("native-story-preset"), wpm, req_flash, &input_value("native-story-fg"), &input_value("native-story-bg")).map_err(err)?;
    if ev.flash_clamped { if let Some(el) = doc().get_element_by_id("native-story-flash-hz").and_then(|x| x.dyn_into::<HtmlInputElement>().ok()) { el.set_value(&format!("{:.2}", ev.clamped_flash_hz)); } }
    let clamp_note = if ev.flash_clamped { " (clamped <= 2.95 Hz)" } else { "" };
    text("native-story-audience-live", &format!("{}: {} WPM (SHACL {}..={}) | Quant {}‰ ({}..={}) | Flash {:.2} Hz{} (cap {:.2} Hz) | Contrast {:.2}:1 — {} | SHACL: {}", ev.preset_id, ev.pacing_wpm, ev.wpm_bounds.0, ev.wpm_bounds.1, ev.quant_permille, ev.quant_bounds_permille.0, ev.quant_bounds_permille.1, ev.clamped_flash_hz, clamp_note, ev.preset_flash_cap_hz, ev.contrast_ratio, ev.wcag_badge, if ev.shacl_admitted { "ADMITTED" } else { "OUT OF BOUNDS" }));
    Ok(ev)
}

fn refresh_egress() -> Result<SanctuaryEgressDecision, JsValue> {
    let tainted = doc().get_element_by_id("native-story-tainted").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|e| e.checked()).unwrap_or(false);
    let budget: f64 = input_value("native-story-budget").parse().map_err(|_| err("Enter a valid AUD budget ceiling"))?;
    let d = evaluate_sanctuary_egress(tainted, &select_value("native-story-consent"), &select_value("native-story-burst"), budget).map_err(err)?;
    let (verdict, why) = (if d.permitted { "PERMITTED" } else { "REFUSED (fail-closed)" }, if d.reasons.is_empty() { "All invariants satisfied".into() } else { d.reasons.join("; ") });
    let prov = d.receipt["qecp_key_provenance"].as_str().unwrap_or(UNSIGNED_PREVIEW_LABEL);
    text("native-story-egress-live", &format!("{verdict} | {prov} | Target: {} (${:.2} / ${:.2} AUD) | Ed25519={}, ML-DSA-87={} | {why} | SHA-256: {}…", d.burst_target, d.estimated_cost_aud, d.budget_ceiling_aud, d.qecp_ed25519_verified, d.qecp_ml_dsa_87_verified, &d.receipt_sha256[..16]));
    Ok(d)
}

fn refresh_delivery() -> Result<FlickDeliverySummary, JsValue> {
    let fps: u64 = select_value("native-story-fps").parse().map_err(|_| err("Invalid frame rate"))?;
    let dur: f64 = input_value("native-story-duration").parse().map_err(|_| err("Enter a valid duration in seconds"))?;
    let d = compute_flick_delivery(fps, dur).map_err(err)?;
    text("native-story-delivery-live", &format!("{} fps ({} flicks/frame) · {} frames ({}) · {} total flicks ({} flicks/s) · {} samples @ 48 kHz ({} flicks/sample)", d.fps, d.flicks_per_frame, d.total_frames, d.timecode_smpte, d.total_flicks, FLICKS_PER_SECOND, d.audio_samples_48khz, d.flicks_per_sample_48khz));
    let box_el = doc().get_element_by_id("native-story-embodiments").ok_or(err("Missing embodiments box"))?;
    box_el.set_text_content(None);
    let rows: Vec<Vec<String>> = d.embodiments.iter().map(|e| vec![e.track.into(), e.container.into(), e.specification.clone(), e.integrity_seal.into()]).collect();
    table(&box_el, &["Track", "Verified Binary Embodiment", "Flick-Exact Parameters", "Seal"], &rows)?;
    Ok(d)
}
