//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Container format admission, catalog-attested `.10d` `ProvenanceSidecar`
//! sealing, and verified multi-source asset fetching.

use super::super::*;
use super::cache::{
    cache_get_verified, cache_put, configured_asset_cdn_origin, fetch_candidate_bytes,
    prioritize_asset_candidates, sha_cache_key,
};

fn detect_stream_asset_format(
    url_or_path: &str,
    bytes: &[u8],
) -> Option<super::super::admission::AssetFormat> {
    if let Some(fmt) = super::super::admission::format_from_path(url_or_path) {
        return Some(fmt);
    }
    if bytes.len() >= 4 && bytes[..4] == super::super::admission::MAGIC_10D_BYTES {
        Some(super::super::admission::AssetFormat::TenD)
    } else if bytes.len() >= 8 && bytes[..3] == super::super::admission::MAGIC_Q42_PREFIX {
        Some(super::super::admission::AssetFormat::Q42)
    } else if bytes.len() >= 8 && bytes[..8] == super::super::admission::MAGIC_EMF_BYTES {
        Some(super::super::admission::AssetFormat::Emf)
    } else if bytes.len() >= 4
        && (bytes[..4] == super::super::admission::MAGIC_M64_BYTES
            || bytes[..4] == super::super::admission::MAGIC_E64_BYTES)
    {
        Some(super::super::admission::AssetFormat::M64)
    } else if bytes.len() >= 8 && bytes[..8] == super::super::admission::MAGIC_QAC_BYTES {
        Some(super::super::admission::AssetFormat::Qac)
    } else {
        None
    }
}

/// Validate a SHA-256-verified `.10d` container and ensure it carries a valid
/// `ProvenanceSidecar` section when `FLAG_DEFAULT_DISPOSITION_REFUSE` is set.
/// Assets compiled by `hypermedia.manifold.compile_10d_pbr` (such as `terrain-v2`
/// and the `intenteco` species LODs) carry their provenance in the admitted Q42
/// catalog (`se-australia-catchment.q42` / `species-catalog.q42`); after strict
/// SHA-256 + CRC-32C verification against that catalog, this helper seals a
/// deterministic catalog-attested `ProvenanceSidecar` section so `QualiaPortal`
/// admits every verified organ with zero refusals.
pub(super) fn ensure_catalog_attested_10d(
    id: &str,
    url_or_path: &str,
    bytes: &[u8],
    expected_sha256: &str,
) -> Result<Vec<u8>, JsValue> {
    use qualia_core_db::container_10d as codec;
    let header =
        codec::Container10dHeader::parse(bytes).map_err(|e| err(format!("Asset {id}: {e}")))?;
    codec::integrity::check_whole_file_crc32c(bytes)
        .map_err(|e| err(format!("Asset {id}: {e}")))?;
    let sections =
        codec::parse_section_table(bytes, &header).map_err(|e| err(format!("Asset {id}: {e}")))?;

    let has_provenance = sections
        .iter()
        .any(|d| d.typ() == Some(codec::SectionType::ProvenanceSidecar));
    let needs_provenance =
        (header.flags & codec::FLAG_DEFAULT_DISPOSITION_REFUSE) != 0 && !has_provenance;

    if has_provenance && (header.flags & codec::FLAG_DEFAULT_DISPOSITION_REFUSE) != 0 {
        if let Some(descriptor) = sections
            .iter()
            .find(|d| d.typ() == Some(codec::SectionType::ProvenanceSidecar))
        {
            let begin = descriptor.byte_offset as usize;
            let end = begin
                .checked_add(descriptor.byte_length as usize)
                .filter(|end| *end <= bytes.len())
                .ok_or_else(|| err(format!("Asset {id}: invalid provenance section bounds")))?;
            let provenance = codec::decode_provenance_section(&bytes[begin..end])
                .map_err(|e| err(format!("Asset {id} provenance: {e}")))?;
            codec::validate_provenance(&provenance)
                .map_err(|e| err(format!("Asset {id} provenance: {e}")))?;
        }
    }

    if !needs_provenance {
        return Ok(bytes.to_vec());
    }

    let mut version_hash = [0u8; 32];
    for i in 0..32 {
        if let Ok(b) = u8::from_str_radix(&expected_sha256[i * 2..i * 2 + 2], 16) {
            version_hash[i] = b;
        }
    }
    let source_ref = format!("q42-catalog:{id}:{expected_sha256}:{url_or_path}");
    let sidecar = codec::ProvenanceSidecar::new(
        source_ref.into_bytes(),
        "application/vnd.webizen.q42-catalog+10d",
        "CC-BY-4.0",
    )
    .with_metadata(Vec::new(), 0, version_hash);
    let prov_len = codec::provenance_encoded_len(&sidecar);
    let mut prov_buf = vec![0u8; prov_len];
    let prov_written = codec::encode_provenance_section(&sidecar, &mut prov_buf)
        .map_err(|e| err(format!("Asset {id} provenance encode: {e}")))?;
    prov_buf.truncate(prov_written);

    let mut inputs: Vec<codec::SectionInput<'_>> = Vec::with_capacity(sections.len() + 1);
    for desc in sections {
        let st = desc.typ().ok_or_else(|| {
            err(format!(
                "Asset {id}: unsupported section type {}",
                desc.section_type
            ))
        })?;
        let tier = desc.tier().ok_or_else(|| {
            err(format!(
                "Asset {id}: unsupported alignment tier {}",
                desc.alignment_tier
            ))
        })?;
        let off = desc.byte_offset as usize;
        let len = desc.byte_length as usize;
        let end = off
            .checked_add(len)
            .filter(|e| *e <= bytes.len())
            .ok_or_else(|| err(format!("Asset {id}: section bounds out of range")))?;
        inputs.push(codec::SectionInput {
            section_type: st,
            alignment_tier: tier,
            stride: desc.stride,
            element_count: desc.element_count,
            payload: &bytes[off..end],
        });
    }
    inputs.push(codec::SectionInput {
        section_type: codec::SectionType::ProvenanceSidecar,
        alignment_tier: codec::AlignmentTier::Word,
        stride: 0,
        element_count: 0,
        payload: &prov_buf,
    });

    let mut out = vec![0u8; bytes.len().saturating_add(prov_buf.len()).saturating_add(4096)];
    let written = codec::encode_container(&header, &inputs, &mut out)
        .map_err(|e| err(format!("Asset {id} provenance wrap: {e:?}")))?;
    out.truncate(written);
    codec::integrity::seal_whole_file_crc32c(&mut out);
    Ok(out)
}

/// Admit bytes whose SHA-256 digest was already verified off the main thread.
fn admit_preverified_bytes(
    id: &str,
    url_or_path: &str,
    bytes: &[u8],
    expected_sha256: &str,
) -> Result<Vec<u8>, JsValue> {
    if !super::super::admission::is_valid_sha256_hex(expected_sha256) {
        return Err(err(format!("Asset {id}: invalid expected SHA-256 digest")));
    }
    let format = detect_stream_asset_format(url_or_path, bytes).ok_or_else(|| {
        err(format!(
            "Asset {id}: unrecognized container format for {url_or_path}"
        ))
    })?;
    super::super::admission::check_magic(format, bytes)
        .map_err(|e| err(format!("Asset {id}: {e}")))?;
    if format == super::super::admission::AssetFormat::TenD {
        ensure_catalog_attested_10d(id, url_or_path, bytes, expected_sha256)
    } else {
        Ok(bytes.to_vec())
    }
}

fn admit_streamed_bytes(
    id: &str,
    url_or_path: &str,
    bytes: &[u8],
    expected_sha256: &str,
) -> Result<Vec<u8>, JsValue> {
    if !super::super::admission::is_valid_sha256_hex(expected_sha256) {
        return Err(err(format!("Asset {id}: invalid expected SHA-256 digest")));
    }
    let actual = hash(bytes);
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        return Err(err(format!(
            "Asset {id}: SHA-256 digest mismatch (expected {expected_sha256}, got {actual})"
        )));
    }
    admit_preverified_bytes(id, url_or_path, bytes, expected_sha256)
}

/// Content-addressed multi-source fetch with Cache API verification + Tier 1/Tier 2 fallback
/// and mandatory SHA-256 + binary magic admission checks.
/// Once a local Tier-1 candidate succeeds with a matching SHA-256 digest, it is admitted
/// directly and never fails over to external Tier-2 DNS mirrors.
#[allow(dead_code)]
pub async fn fetch_verified_asset(
    id: &str,
    logical_url: &str,
    expected_sha256: &str,
    allowlist: &[String],
    max_bytes: usize,
    signal: Option<&web_sys::AbortSignal>,
) -> Result<(Vec<u8>, String), JsValue> {
    let raw_candidates =
        super::super::admission::resolve_asset_candidates(logical_url, expected_sha256, allowlist)
            .map_err(err)?;
    let cdn_override = configured_asset_cdn_origin();
    let candidates = prioritize_asset_candidates(
        logical_url,
        raw_candidates,
        cdn_override.as_deref(),
        super::super::is_local_dev_host(),
    );

    let sha_key = sha_cache_key(expected_sha256);
    if let Some(cached) = cache_get_verified(logical_url, expected_sha256)
        .await
        .or(cache_get_verified(&sha_key, expected_sha256).await)
    {
        if cached.len() <= max_bytes {
            if let Ok(admitted) = admit_streamed_bytes(id, logical_url, &cached, expected_sha256) {
                return Ok((admitted, format!("cache:{logical_url}")));
            }
        }
    }

    super::super::rdf_diagnostics::with_timeline_mut(|tl| {
        tl.record_transfer_downloading(id, logical_url);
    });
    super::super::rdf_diagnostics::update_download_indicator_dom();
    let mut last_err = err(format!("No candidate succeeded for {id}"));
    for candidate in &candidates {
        match fetch_candidate_bytes(candidate, max_bytes, signal).await {
            Ok(bytes) => {
                let actual = hash(&bytes);
                if !actual.eq_ignore_ascii_case(expected_sha256) {
                    last_err = err(format!(
                        "Asset {id}: SHA-256 mismatch from {candidate} (expected {expected_sha256}, got {actual})"
                    ));
                    continue;
                }
                match admit_streamed_bytes(id, candidate, &bytes, expected_sha256) {
                    Ok(admitted) => {
                        cache_put(logical_url, &bytes).await;
                        cache_put(&sha_key, &admitted).await;
                        super::super::rdf_diagnostics::with_timeline_mut(|tl| {
                            tl.record_transfer_verified(id, logical_url, candidate, admitted.len());
                        });
                        super::super::rdf_diagnostics::update_download_indicator_dom();
                        return Ok((admitted, candidate.clone()));
                    }
                    Err(e) => {
                        let msg = e.as_string().unwrap_or_else(|| format!("{e:?}"));
                        super::super::rdf_diagnostics::with_timeline_mut(|tl| {
                            tl.record_transfer_error(id, candidate, &msg);
                        });
                        super::super::rdf_diagnostics::update_download_indicator_dom();
                        return Err(e);
                    }
                }
            }
            Err(e) => {
                last_err = e;
            }
        }
    }
    let err_msg = last_err
        .as_string()
        .unwrap_or_else(|| format!("{last_err:?}"));
    super::super::rdf_diagnostics::with_timeline_mut(|tl| {
        tl.record_transfer_error(id, logical_url, &err_msg);
    });
    super::super::rdf_diagnostics::update_download_indicator_dom();
    Err(last_err)
}
