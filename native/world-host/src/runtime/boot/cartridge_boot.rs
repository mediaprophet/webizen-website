//! Boot-time cartridge index loader (`data/ewm/cartridges/index.q42.yaml` + `?cartridge=` +
//! `data-cartridge` canvas attribute) populating `CartridgeDeck` before asset streaming.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::*;

const DEFAULT_CARTRIDGE_INDEX_URL: &str = "/data/ewm/cartridges/index.q42.yaml";

fn query_cartridge_urls(query: &str) -> Vec<String> {
    query
        .trim_start_matches('?')
        .split('&')
        .filter_map(|pair| {
            let (k, v) = pair.split_once('=')?;
            if k == "cartridge" && !v.trim().is_empty() {
                Some(v.trim().to_string())
            } else {
                None
            }
        })
        .collect()
}

/// Fetch and mount boot cartridges declared in `index.q42.yaml` plus any explicit
/// `?cartridge=` query overrides or `<canvas data-cartridge="...">` entries.
pub(super) async fn load_boot_cartridges(
    canvas: &HtmlCanvasElement,
    query: &str,
) -> (Vec<String>, Option<Value>) {
    let mut mounted_ids = Vec::new();
    let index_url = canvas
        .get_attribute("data-cartridge-index")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_CARTRIDGE_INDEX_URL.to_string());

    if let Ok(raw_index) = bytes(&index_url, 512 * 1024).await {
        if let Ok(index) = crate::cartridge_bridge::parse_cartridge_index_bytes(&raw_index) {
            let boot_set: BTreeSet<&str> = index
                .boot_cartridges
                .iter()
                .map(String::as_str)
                .collect();
            for entry in &index.available_cartridges {
                if !(entry.default_boot || boot_set.contains(entry.id.as_str())) {
                    continue;
                }
                if let Ok(raw) = bytes(&entry.url, 2 * 1024 * 1024).await {
                    if !entry.sha256.is_empty() && hash(&raw) != entry.sha256 {
                        web_sys::console::warn_1(
                            &format!(
                                "[webizen::cartridge] digest mismatch for boot cartridge {}; skipping",
                                entry.id
                            )
                            .into(),
                        );
                        continue;
                    }
                    let origin = format!("boot:{}", entry.url);
                    if let Ok(receipt) = crate::cartridge_bridge::mount_cartridge_manifest_bytes(
                        &raw, &origin, false,
                    ) {
                        mounted_ids.push(receipt.id);
                    }
                }
            }
        }
    }

    let mut extra_urls = query_cartridge_urls(query);
    if let Some(attr) = canvas.get_attribute("data-cartridge") {
        for part in attr.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            extra_urls.push(part.to_string());
        }
    }
    for url in extra_urls {
        if let Ok(raw) = bytes(&url, 8 * 1024 * 1024).await {
            let origin = format!("query:{url}");
            if url.ends_with(".q42.yaml")
                || url.ends_with(".yaml")
                || url.ends_with(".yml")
                || url.ends_with(".cborld")
                || url.ends_with(".json")
            {
                if let Ok(receipt) =
                    crate::cartridge_bridge::mount_cartridge_manifest_bytes(&raw, &origin, true)
                {
                    mounted_ids.push(receipt.id);
                }
            } else if let Ok(info) = crate::cartridge_bridge::mount_cartridge_raw_bytes(&url, &raw) {
                mounted_ids.push(info.name);
            }
        }
    }

    play::set_cartridge_pin_map(crate::cartridge_bridge::cartridge_pin_map_snapshot());
    play::set_cartridge_origin_wgs84(crate::cartridge_bridge::cartridge_origin_wgs84());

    let rig_json = crate::cartridge_bridge::cartridge_realism_rig()
        .and_then(|rig| serde_json::to_value(rig).ok());
    (mounted_ids, rig_json)
}
