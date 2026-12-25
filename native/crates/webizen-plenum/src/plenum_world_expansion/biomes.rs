//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Unified Plenum World Index (`plenum-world-index.json`) and Spatial Audio Cue Registry (`audio-cues.json`).

use serde::{Deserialize, Serialize};

use super::haversine_km;

// ---------------------------------------------------------------------------
// 1. Unified Plenum World Index (`data/ewm/plenum-world-index.json`)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wgs84Anchor {
    pub lat_deg: f64,
    pub lon_deg: f64,
    #[serde(default)]
    pub alt_m: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HistoricalEpochClock {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub navigator_slug: String,
    #[serde(default)]
    pub navigator_uri: String,
    #[serde(default)]
    pub eras: Vec<String>,
    #[serde(default)]
    pub valid_from_year: i32,
    #[serde(default)]
    pub valid_to_year: i32,
    #[serde(default)]
    pub tick: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldIndexSummary {
    #[serde(default)]
    pub total_zones: usize,
    #[serde(default)]
    pub pre_existing_zones: usize,
    #[serde(default)]
    pub expansion_zones: usize,
    #[serde(default)]
    pub removed_bogus_zones: Vec<String>,
    #[serde(default)]
    pub total_assets: usize,
    #[serde(default)]
    pub skl1_rigged_neural_models: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpatialZoneEntry {
    pub zone_id: String,
    #[serde(default)]
    pub zone_uri: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub relative_dir: String,
    #[serde(default)]
    pub zone_category: String,
    #[serde(default)]
    pub region_group: String,
    #[serde(default)]
    pub expansion_packet: Option<String>,
    #[serde(default)]
    pub wave: Option<u32>,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub wgs84_anchor: Wgs84Anchor,
    #[serde(default)]
    pub priority_layer: i32,
    #[serde(default)]
    pub stream_radius_m: f64,
    #[serde(default)]
    pub edge_skirt_m: f64,
    #[serde(default)]
    pub hmc_bundles: Vec<String>,
    #[serde(default)]
    pub q42_volumes: Vec<String>,
    #[serde(default)]
    pub legacy_scene_json_present: bool,
    #[serde(default)]
    pub osm_surveyed: bool,
    #[serde(default)]
    pub epoch_tags: Vec<String>,
    #[serde(default)]
    pub publishable_as_is: bool,
    #[serde(default)]
    pub human_review_status: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UnifiedWorldIndex {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub generated_at_utc: String,
    #[serde(default)]
    pub copyright: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub governance: String,
    #[serde(default)]
    pub enforcement_mode: String,
    #[serde(default)]
    pub human_review_status: String,
    #[serde(default)]
    pub historical_epoch_clock: Option<HistoricalEpochClock>,
    #[serde(default)]
    pub summary: WorldIndexSummary,
    #[serde(default)]
    pub zones: Vec<SpatialZoneEntry>,
}

impl UnifiedWorldIndex {
    pub fn from_json_str(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Returns all zones within `radius_km` of `(lat_deg, lon_deg)` using Haversine distance,
    /// sorted by ascending distance from the query point.
    pub fn zones_within_radius_km(
        &self,
        lat_deg: f64,
        lon_deg: f64,
        radius_km: f64,
    ) -> Vec<&SpatialZoneEntry> {
        if radius_km < 0.0 || !radius_km.is_finite() {
            return Vec::new();
        }
        let mut hits: Vec<(&SpatialZoneEntry, f64)> = self
            .zones
            .iter()
            .filter_map(|zone| {
                let d_km = haversine_km(
                    lat_deg,
                    lon_deg,
                    zone.wgs84_anchor.lat_deg,
                    zone.wgs84_anchor.lon_deg,
                );
                if d_km <= radius_km {
                    Some((zone, d_km))
                } else {
                    None
                }
            })
            .collect();
        hits.sort_by(|a, b| a.1.total_cmp(&b.1));
        hits.into_iter().map(|(zone, _)| zone).collect()
    }

    /// Returns all zones tagged for `epoch_id` (e.g. `"Pre-2013"`, `"2013-2026"`, `"2027+"`).
    pub fn zones_for_epoch(&self, epoch_id: &str) -> Vec<&SpatialZoneEntry> {
        self.zones
            .iter()
            .filter(|zone| zone.epoch_tags.iter().any(|tag| tag == epoch_id))
            .collect()
    }

    pub fn find_zone(&self, zone_id: &str) -> Option<&SpatialZoneEntry> {
        self.zones.iter().find(|zone| zone.zone_id == zone_id)
    }
}

// ---------------------------------------------------------------------------
// 4. Spatial Audio Cue Registry (`data/ewm/plenum/audio-cues.json`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AcousticPolicy {
    pub acoustic_spl_cap_dbfs: f64,
    pub narrator_duck_db: f64,
    #[serde(default)]
    pub sample_rate_hz: u32,
    #[serde(default)]
    pub channels: u16,
    #[serde(default)]
    pub bit_depth: u16,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub max_cue_bytes: usize,
    #[serde(default)]
    pub synthesis_provenance: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioCueEntry {
    pub id: String,
    pub filename: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub bytes: usize,
    #[serde(default)]
    pub duration_s: f64,
    #[serde(default)]
    pub sample_rate_hz: u32,
    #[serde(default)]
    pub channels: u16,
    #[serde(default)]
    pub bit_depth: u16,
    #[serde(rename = "loop", default)]
    pub loop_playback: bool,
    pub peak_dbfs: f64,
    #[serde(default)]
    pub rms_dbfs: f64,
    pub acoustic_spl_cap_dbfs: f64,
    pub narrator_duck_db: f64,
    pub attenuation_radius_m: f64,
    #[serde(default)]
    pub ref_distance_m: f64,
    #[serde(default)]
    pub rolloff_model: String,
    #[serde(default)]
    pub common_name: String,
    #[serde(default)]
    pub species_or_vehicle_slugs: Vec<String>,
    #[serde(default)]
    pub skl1_clip_triggers: Vec<String>,
    #[serde(default)]
    pub activity_window: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedAudioCue<'a> {
    pub cue_id: &'a str,
    pub url: &'a str,
    pub attenuation_radius_m: f64,
    pub acoustic_spl_cap_dbfs: f64,
    pub peak_dbfs: f64,
    pub narrator_duck_db: f64,
    pub loop_playback: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioCueRegistry {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub generated_at: String,
    #[serde(default)]
    pub copyright: String,
    #[serde(default)]
    pub license: String,
    pub acoustic_policy: AcousticPolicy,
    #[serde(default)]
    pub cue_count: usize,
    #[serde(default)]
    pub cues: Vec<AudioCueEntry>,
}

impl AudioCueRegistry {
    pub fn from_json_str(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Resolves the matching spatial audio cue for a species/vehicle `slug` and `skl1_clip`
    /// trigger, returning its audio URL, attenuation radius, and `AcousticSPLCap` dBFS.
    pub fn resolve_cue(&self, slug: &str, skl1_clip: &str) -> Option<ResolvedAudioCue<'_>> {
        self.cues
            .iter()
            .find(|cue| {
                cue.species_or_vehicle_slugs.iter().any(|s| s == slug)
                    && cue.skl1_clip_triggers.iter().any(|clip| clip == skl1_clip)
            })
            .map(|cue| ResolvedAudioCue {
                cue_id: &cue.id,
                url: &cue.url,
                attenuation_radius_m: cue.attenuation_radius_m,
                acoustic_spl_cap_dbfs: cue.acoustic_spl_cap_dbfs,
                peak_dbfs: cue.peak_dbfs,
                narrator_duck_db: cue.narrator_duck_db,
                loop_playback: cue.loop_playback,
            })
    }

    /// Returns `true` when every cue's peak level and declared `AcousticSPLCap` are at or below
    /// `max_dbfs` (default `-6.0` dBFS).
    pub fn all_within_spl_cap(&self, max_dbfs: f64) -> bool {
        self.acoustic_policy.acoustic_spl_cap_dbfs <= max_dbfs
            && self
                .cues
                .iter()
                .all(|cue| cue.peak_dbfs <= max_dbfs && cue.acoustic_spl_cap_dbfs <= max_dbfs)
    }

    /// Returns `true` when every cue references a canonical `.qac` container URL (zero `.wav` paths).
    pub fn all_canonical_qac_urls(&self) -> bool {
        !self.cues.is_empty()
            && self.cues.iter().all(|cue| {
                cue.filename.ends_with(".qac")
                    && cue.url.ends_with(".qac")
                    && !cue.url.ends_with(".wav")
                    && (cue.url.starts_with("https://raw.githubusercontent.com/intenteco/")
                        || cue.url.starts_with("https://raw.githubusercontent.com/qualia-poiesis/")
                        || cue.url.starts_with("/intenteco/")
                        || cue.url.starts_with("/poiesis/"))
            })
    }
}
