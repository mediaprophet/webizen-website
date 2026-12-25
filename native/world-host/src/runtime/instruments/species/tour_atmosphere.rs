//! Guided Ecological Tour Stops, Field Guide Discovery state,
//! SE Australian Time-of-Day lighting presets, and Streaming Status Pill formatter.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EcologicalTourStop {
    pub id: &'static str,
    pub title: &'static str,
    pub zone_label: &'static str,
    pub target: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub movement_mode: &'static str,
    pub activate_rhizosphere: bool,
    pub ocs_regime: &'static str,
    pub altitude_m: Option<f64>,
    pub focus_species_slug: Option<&'static str>,
    pub summary_en_au: &'static str,
}

pub const ECOLOGICAL_TOUR_STOPS: &[EcologicalTourStop] = &[
    EcologicalTourStop {
        id: "campsite-clearing",
        title: "Campsite Clearing",
        zone_label: "(-22, 28) · Local ENU",
        target: [-22.0, 5.4909217, 28.0],
        yaw: 0.63275,
        pitch: 0.17555,
        zoom: 18.8915,
        movement_mode: "observe",
        activate_rhizosphere: false,
        ocs_regime: "LocalEnu",
        altitude_m: None,
        focus_species_slug: None,
        summary_en_au: "Campsite Clearing at (-22, 28) in the Local ENU frame — solar arrays, field desk, and overland party.",
    },
    EcologicalTourStop {
        id: "platypus-creek",
        title: "River Red Gum & Platypus Creek",
        zone_label: "Riparian zone",
        target: [16.8, 2.2, 18.3],
        yaw: 0.45,
        pitch: 0.24,
        zoom: 12.0,
        movement_mode: "walk",
        activate_rhizosphere: false,
        ocs_regime: "LocalEnu",
        altitude_m: None,
        focus_species_slug: Some("ornithorhynchus-anatinus"),
        summary_en_au: "Riparian corridor where River Red Gums anchor shaded pools for foraging Platypus.",
    },
    EcologicalTourStop {
        id: "mountain-ash-canopy",
        title: "Mountain Ash Canopy",
        zone_label: "Montane slope",
        target: [-67.4, 14.5, -60.1],
        yaw: 0.55,
        pitch: 0.22,
        zoom: 18.0,
        movement_mode: "walk",
        activate_rhizosphere: false,
        ocs_regime: "LocalEnu",
        altitude_m: None,
        focus_species_slug: Some("eucalyptus-regnans"),
        summary_en_au: "Cool temperate wet-sclerophyll gully rising toward tall Mountain Ash and Koala canopy habitat.",
    },
    EcologicalTourStop {
        id: "rhizosphere-xray",
        title: "Rhizosphere X-Ray",
        zone_label: "Subterranean .10d + .emf",
        target: [6.7, 2.5, -19.9],
        yaw: 0.35,
        pitch: 0.34,
        zoom: 14.0,
        movement_mode: "walk",
        activate_rhizosphere: true,
        ocs_regime: "LocalEnu",
        altitude_m: None,
        focus_species_slug: Some("eucalyptus-camaldulensis"),
        summary_en_au: "Rhizosphere & Mycelium X-Ray lens active: terrain cutaway reveals root architecture and 0.1-50 Hz bio-electric fluxes.",
    },
    EcologicalTourStop {
        id: "kangaroo-meadow",
        title: "Kangaroo Meadow",
        zone_label: "Woodland clearing",
        target: [86.1, 13.8, 30.7],
        yaw: 0.90,
        pitch: 0.20,
        zoom: 14.0,
        movement_mode: "walk",
        activate_rhizosphere: false,
        ocs_regime: "LocalEnu",
        altitude_m: None,
        focus_species_slug: Some("macropus-giganteus"),
        summary_en_au: "Grassy box-gum woodland clearing on the eastern slope where Eastern Grey Kangaroos graze.",
    },
    EcologicalTourStop {
        id: "community-grounds",
        title: "Cotter & Community Grounds",
        zone_label: "Downstream river terrace",
        target: [52.0, 4.2, 148.0],
        yaw: -0.85,
        pitch: 0.24,
        zoom: 22.0,
        movement_mode: "observe",
        activate_rhizosphere: false,
        ocs_regime: "LocalEnu",
        altitude_m: None,
        focus_species_slug: None,
        summary_en_au: "Community Grounds along the Cotter River reach — cooperative camp bays, solar microgrid, living water, and five historical epochs.",
    },
    EcologicalTourStop {
        id: "star-taxi-pad",
        title: "Star Taxi Pad",
        zone_label: "Space Camp clearing",
        target: [-18.0, 5.5, 31.0],
        yaw: 0.35,
        pitch: 0.20,
        zoom: 11.5,
        movement_mode: "walk",
        activate_rhizosphere: false,
        ocs_regime: "LocalEnu",
        altitude_m: None,
        focus_species_slug: None,
        summary_en_au: "Star Taxi pad beside the Field Studio clearing — press E to board the cabin and ascend from bushland to orbit.",
    },
    EcologicalTourStop {
        id: "earth-solar-orbit",
        title: "Earth & Solar Orbit",
        zone_label: "Solar System · 12,500 km",
        target: [0.0, 12_500_000.0, 0.0],
        yaw: 0.65,
        pitch: 0.42,
        zoom: 18.0,
        movement_mode: "fly",
        activate_rhizosphere: false,
        ocs_regime: "HeliocentricIcrf",
        altitude_m: Some(12_500_000.0),
        focus_species_slug: None,
        summary_en_au: "Earth globe and Solar System vantage — explore Earth, Moon, Sun, Mars, Jupiter, Saturn, and Starman.",
    },
];

pub fn find_tour_stop(id: &str) -> Option<&'static EcologicalTourStop> {
    let mut raw = id.trim();
    if let Some((before_q, _)) = raw.split_once('?') {
        raw = before_q;
    }
    if let Some((before_h, _)) = raw.split_once('#') {
        raw = before_h;
    }
    raw = raw.trim().trim_matches('/');
    let lower = raw.to_ascii_lowercase();
    for prefix in [
        "qualia://spatial/webizen/",
        "qualia://construct/webizen/",
        "qualia://webizen/",
        "https://webizen.au/p/",
        "https://webizen.au/",
    ] {
        if lower.starts_with(prefix) {
            raw = raw[prefix.len()..].trim_matches('/');
            break;
        }
    }
    if (raw.starts_with("http://") || raw.starts_with("https://"))
        && raw.split_once("://").and_then(|(_, r)| r.split_once('/')).is_some()
    {
        if let Some((_, after_scheme)) = raw.split_once("://") {
            if let Some((_, path_part)) = after_scheme.split_once('/') {
                raw = path_part.trim_matches('/');
            }
        }
    }
    if let Some(after_p) = raw.strip_prefix("p/") {
        raw = after_p.trim_matches('/');
    }
    let canonical = match raw {
        "field-studio" | "cotter-field-studio" | "field-studio/riparian-creek" => "campsite-clearing",
        "cotter" | "cotter-corridor/community-grounds" | "m1/community-grounds"
        | "skid-plant" | "cotter-corridor/skid-plant"
        | "living-water" | "cotter-corridor/living-water" => "community-grounds",
        "river-pontoon" | "cotter-corridor/river-pontoon" => "platypus-creek",
        "field-studio/star-taxi-pad" | "m2/star-taxi-pad" => "star-taxi-pad",
        "earth-orbit" | "heliosphere/earth-orbit" | "heliosphere" | "saturn"
        | "heliosphere/saturn" => "earth-solar-orbit",
        other => other,
    };
    ECOLOGICAL_TOUR_STOPS.iter().find(|stop| stop.id == canonical)
}

pub const TOTAL_INTENTECO_SPECIES: usize = 17;
pub const DEFAULT_FLORA_SPECIES: usize = 11;
pub const DEFAULT_FAUNA_SPECIES: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldGuideDiscovery {
    pub discovered: BTreeSet<String>,
    pub total_species: usize,
}

impl Default for FieldGuideDiscovery {
    fn default() -> Self {
        Self::new(TOTAL_INTENTECO_SPECIES)
    }
}

impl FieldGuideDiscovery {
    pub fn new(total_species: usize) -> Self {
        Self {
            discovered: BTreeSet::new(),
            total_species: if total_species == 0 {
                TOTAL_INTENTECO_SPECIES
            } else {
                total_species
            },
        }
    }

    pub fn set_total_species(&mut self, total: usize) {
        if total > 0 {
            self.total_species = total;
        }
    }

    /// Record a discovered species slug; returns `true` if newly added.
    pub fn mark_discovered(&mut self, slug: &str) -> bool {
        let clean = slug.trim();
        if clean.is_empty() {
            return false;
        }
        self.discovered.insert(clean.to_string())
    }

    pub fn is_discovered(&self, slug: &str) -> bool {
        self.discovered.contains(slug.trim())
    }

    pub fn discovered_count(&self) -> usize {
        self.discovered.len().min(self.total_species)
    }

    pub fn badge_label(&self) -> String {
        format!(
            "Discovered {} / {} species",
            self.discovered_count(),
            self.total_species
        )
    }
}

pub const ORBITAL_STARFIELD_ALTITUDE_M: f64 = 10_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimeOfDayPreset {
    Dawn,
    Midday,
    GoldenHour,
    Dusk,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtmosphereLightingSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub sky_preset: u32,
    pub clear_color: [f64; 4],
    pub sun: [f32; 5],
    pub exposure_ev: f32,
    pub starfield_active: bool,
    pub description_en_au: &'static str,
}

impl TimeOfDayPreset {
    pub const fn all() -> &'static [TimeOfDayPreset] {
        &[Self::Dawn, Self::Midday, Self::GoldenHour, Self::Dusk]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dawn => "dawn",
            Self::Midday => "midday",
            Self::GoldenHour => "golden-hour",
            Self::Dusk => "dusk",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Dawn => "Dawn",
            Self::Midday => "Midday",
            Self::GoldenHour => "Golden Hour",
            Self::Dusk => "Dusk",
        }
    }

    pub fn from_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "dawn" => Some(Self::Dawn),
            "midday" | "day" | "noon" => Some(Self::Midday),
            "golden-hour" | "golden_hour" | "golden" | "afternoon" => Some(Self::GoldenHour),
            "dusk" | "twilight" | "evening" => Some(Self::Dusk),
            _ => None,
        }
    }

    pub const fn spec(self) -> AtmosphereLightingSpec {
        match self {
            Self::Dawn => AtmosphereLightingSpec {
                id: "dawn",
                label: "Dawn",
                sky_preset: 2,
                clear_color: [0.68, 0.56, 0.58, 1.0],
                sun: [0.82, 0.24, 0.42, 1.35, 0.34],
                exposure_ev: -0.05,
                starfield_active: false,
                description_en_au: "Cool eucalyptus-mist SE Australian dawn with low eastern sunlight.",
            },
            Self::Midday => AtmosphereLightingSpec {
                id: "midday",
                label: "Midday",
                sky_preset: 1,
                clear_color: [0.36, 0.58, 0.86, 1.0],
                sun: [-0.45, 0.82, 0.34, 1.75, 0.30],
                exposure_ev: 0.0,
                starfield_active: false,
                description_en_au: "Clear southern tablelands midday light across creek and woodland canopy.",
            },
            Self::GoldenHour => AtmosphereLightingSpec {
                id: "golden-hour",
                label: "Golden Hour",
                sky_preset: 2,
                clear_color: [0.90, 0.58, 0.34, 1.0],
                sun: [-0.84, 0.22, -0.44, 1.45, 0.34],
                exposure_ev: 0.10,
                starfield_active: false,
                description_en_au: "Warm ochre-amber afternoon raking across River Red Gums and kangaroo grass.",
            },
            Self::Dusk => AtmosphereLightingSpec {
                id: "dusk",
                label: "Dusk",
                sky_preset: 3,
                clear_color: [0.09, 0.13, 0.24, 1.0],
                sun: [-0.30, 0.72, -0.58, 0.62, 0.18],
                exposure_ev: -0.15,
                starfield_active: false,
                description_en_au: "Deep southern twilight descending over the catchment.",
            },
        }
    }
}

/// Resolve sky/sun preset for the active time-of-day and OCS altitude, switching
/// to the orbital starfield cue above `10,000 m`.
pub fn resolve_atmosphere_for_altitude(
    preset: TimeOfDayPreset,
    altitude_m: f64,
) -> AtmosphereLightingSpec {
    if altitude_m.is_finite() && altitude_m >= ORBITAL_STARFIELD_ALTITUDE_M {
        AtmosphereLightingSpec {
            id: preset.as_str(),
            label: preset.label(),
            sky_preset: 0,
            clear_color: [0.02, 0.03, 0.07, 1.0],
            sun: [0.55, 0.42, 0.72, 1.95, 0.14],
            exposure_ev: 0.0,
            starfield_active: true,
            description_en_au: "Orbital starfield atmosphere active above 10 km in OcsFrameTree.",
        }
    } else {
        preset.spec()
    }
}

pub fn format_streaming_status_pill(
    selected_backend: Option<&str>,
    device_tier: Option<&str>,
    is_mobile: bool,
    species_count: usize,
    ewm_phase: Option<&str>,
) -> String {
    let backend_label = match selected_backend.map(str::trim) {
        Some(b) if b.eq_ignore_ascii_case("webgpu") => "WebGPU",
        Some(b) if b.eq_ignore_ascii_case("webgl2") => "WebGL2",
        Some(b) if !b.is_empty() => b,
        _ => "Native GPU",
    };
    let tier_norm = device_tier.map(str::trim).map(str::to_ascii_lowercase);
    let tier_label = match tier_norm.as_deref() {
        Some("tier-a") => "Tier A",
        Some("tier-b") => "Tier B",
        Some("tier-c") => "Tier C",
        Some(other) if !other.is_empty() => other,
        _ => "Tier B",
    };
    let mut parts = vec![backend_label.to_string(), tier_label.to_string()];
    if is_mobile {
        parts.push("Mobile".to_string());
    }
    if let Some(phase) = ewm_phase.map(str::trim).filter(|p| !p.is_empty()) {
        parts.push(phase.to_string());
    }
    if species_count > 0 {
        parts.push(format!("{species_count} species"));
    }
    parts.join(" · ")
}
