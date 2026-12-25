//! Async Q42 vault & cartridge loader for the historical dossier story drawer.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::super::knowledge::{lex_text_pub, QuinIndex};
use super::super::*;
use super::data::{
    clean_rdf_label, hydrate_from_cartridge_bytes, resolve_temporal_events, EpistemicClaimItem,
    StorySceneItem, TimeScale, CIVICS_NS, CORE_Q42_URL, DCTERMS_DESC, DCTERMS_TITLE,
    HISTORY_CARTRIDGE_URL, PLATES_Q42_URL, RDFS_LABEL, RDF_TYPE, STORIES_Q42_URL,
};
use super::drawer::mount_story_drawer_dom;
use super::navigator::populate_event_pins;
use std::cell::RefCell;
use std::rc::Rc;

pub(in super::super) fn install_story_drawer_async(state: Shared) {
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(cartridge_raw) = super::super::bytes(HISTORY_CARTRIDGE_URL, 2 * 1024 * 1024).await {
            if hydrate_from_cartridge_bytes(&cartridge_raw) {
                if let Some(row3) = doc().get_element_by_id("st-event-pins-row") {
                    let active_scale = Rc::new(RefCell::new(TimeScale::Years));
                    let events = resolve_temporal_events();
                    let _ = populate_event_pins(&row3, &state, &active_scale, &events);
                }
            }
        }
        let mut story_host = PoetSnapshot::default();
        let mut loaded_vaults = 0usize;
        for (tag, url, name) in [
            ("stories", STORIES_Q42_URL, "stories_registry_v2.q42"),
            ("core", CORE_Q42_URL, "australian_history_core_v1.q42"),
            ("plates", PLATES_Q42_URL, "georef_plates_v1.q42"),
        ] {
            if let Ok(raw) = super::super::bytes(url, 4 * 1024 * 1024).await {
                if super::super::knowledge::admit(&mut story_host, &raw, tag, name).is_ok() {
                    loaded_vaults += 1;
                }
            }
        }
        let mut scenes: Vec<StorySceneItem> = Vec::new();
        let mut claims: Vec<EpistemicClaimItem> = Vec::new();
        if let Ok(idx) = QuinIndex::from_host(&story_host) {
            for ((subj, pred), objs) in &idx.index {
                if pred == RDF_TYPE
                    && objs
                        .iter()
                        .any(|o| o.contains("StoryScene") || o.contains("Scene"))
                {
                    let title = idx
                        .many(subj, DCTERMS_TITLE)
                        .into_iter()
                        .next()
                        .or_else(|| idx.many(subj, RDFS_LABEL).into_iter().next())
                        .map(|v| clean_rdf_label(&lex_text_pub(&v)))
                        .unwrap_or_else(|| subj.rsplit('/').next().unwrap_or(subj).to_string());
                    let desc = idx
                        .many(subj, DCTERMS_DESC)
                        .into_iter()
                        .next()
                        .map(|v| clean_rdf_label(&lex_text_pub(&v)))
                        .unwrap_or_default();
                    let year = idx
                        .many(subj, &format!("{CIVICS_NS}year"))
                        .into_iter()
                        .next()
                        .or_else(|| {
                            idx.many(subj, &format!("{CIVICS_NS}epochStartYear"))
                                .into_iter()
                                .next()
                        })
                        .and_then(|v| lex_text_pub(&v).parse::<i64>().ok())
                        .unwrap_or(1834);
                    let track = if subj.contains("track_b")
                        || title.contains("Macfarlane")
                        || title.contains("Omeo")
                    {
                        "Track B · Macfarlane & Omeo".to_string()
                    } else if subj.contains("track_a") || title.contains("Lhotsky") {
                        "Track A · Dr. John Lhotsky".to_string()
                    } else if subj.contains("13") {
                        "Convergence · civics.au".to_string()
                    } else {
                        "Unified Trunk · 1834".to_string()
                    };
                    scenes.push(StorySceneItem {
                        id: subj.rsplit('/').next().unwrap_or(subj).to_string(),
                        title,
                        desc,
                        year,
                        track,
                    });
                }
                if pred == RDF_TYPE
                    && objs
                        .iter()
                        .any(|o| o.contains("EpistemicClaim") || o.contains("HistoricalClaim"))
                {
                    let label = idx
                        .many(subj, RDFS_LABEL)
                        .into_iter()
                        .next()
                        .or_else(|| idx.many(subj, DCTERMS_DESC).into_iter().next())
                        .map(|v| clean_rdf_label(&lex_text_pub(&v)))
                        .unwrap_or_else(|| subj.rsplit('/').next().unwrap_or(subj).to_string());
                    let status = idx
                        .many(subj, "https://ns.webcivics.net/plenum/episteme#epistemicStatus")
                        .into_iter()
                        .next()
                        .or_else(|| {
                            idx.many(subj, &format!("{CIVICS_NS}epistemicStatus"))
                                .into_iter()
                                .next()
                        })
                        .map(|v| clean_rdf_label(&lex_text_pub(&v)))
                        .unwrap_or_else(|| "corroborated_primary_source".to_string());
                    let source = idx
                        .many(subj, "http://www.w3.org/ns/prov#wasDerivedFrom")
                        .into_iter()
                        .next()
                        .or_else(|| {
                            idx.many(subj, "http://purl.org/dc/terms/source")
                                .into_iter()
                                .next()
                        })
                        .map(|v| clean_rdf_label(&lex_text_pub(&v)))
                        .unwrap_or_else(|| "Primary archival dossier (.q42)".to_string());
                    claims.push(EpistemicClaimItem {
                        id: subj.rsplit('/').next().unwrap_or(subj).to_string(),
                        label,
                        status,
                        source,
                    });
                }
            }
        }
        scenes.sort_by(|a, b| a.id.cmp(&b.id));
        claims.sort_by(|a, b| a.id.cmp(&b.id));
        let _ = mount_story_drawer_dom(&state, loaded_vaults, &scenes, &claims);
    });
}
