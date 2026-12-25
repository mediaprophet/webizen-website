//! 5-Epoch Time Viewport and People-Led Community Noticeboard entries.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

/// Five-epoch temporal viewport over a real or staged place.
/// Assets stream matching `.10d` / `.m64` / `.q42` layers per selected epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TimeViewport {
    Palaeo,
    Pastoral,
    Recent,
    #[default]
    Present,
    NearFuture,
}

impl TimeViewport {
    pub const ALL: [TimeViewport; 5] = [
        TimeViewport::Palaeo,
        TimeViewport::Pastoral,
        TimeViewport::Recent,
        TimeViewport::Present,
        TimeViewport::NearFuture,
    ];

    pub fn from_slug(slug: &str) -> Option<Self> {
        let trimmed = slug.trim();
        match trimmed {
            "palaeo" => Some(Self::Palaeo),
            "pastoral" => Some(Self::Pastoral),
            "recent" => Some(Self::Recent),
            "present" => Some(Self::Present),
            "nearFuture" | "near-future" => Some(Self::NearFuture),
            _ => match trimmed.to_ascii_lowercase().as_str() {
                "palaeo" => Some(Self::Palaeo),
                "pastoral" => Some(Self::Pastoral),
                "recent" => Some(Self::Recent),
                "present" => Some(Self::Present),
                "nearfuture" | "near-future" | "near_future" => Some(Self::NearFuture),
                _ => None,
            },
        }
    }

    pub const fn as_slug(&self) -> &'static str {
        match self {
            Self::Palaeo => "palaeo",
            Self::Pastoral => "pastoral",
            Self::Recent => "recent",
            Self::Present => "present",
            Self::NearFuture => "nearFuture",
        }
    }

    pub const fn short_label(&self) -> &'static str {
        match self {
            Self::Palaeo => "~10 kya Country",
            Self::Pastoral => "~1926 Pastoral",
            Self::Recent => "~2016 Recent",
            Self::Present => "2026 Present",
            Self::NearFuture => "~2031 Civics Kit",
        }
    }

    pub const fn bar_chip_label(&self) -> &'static str {
        match self {
            Self::Palaeo => "Epoch: ~10kya",
            Self::Pastoral => "Epoch: ~1926",
            Self::Recent => "Epoch: ~2016",
            Self::Present => "Epoch: 2026",
            Self::NearFuture => "Epoch: ~2031 Kit",
        }
    }

    pub const fn embed_pill_label(&self) -> &'static str {
        match self {
            Self::Palaeo => "~10kya",
            Self::Pastoral => "1926",
            Self::Recent => "2016",
            Self::Present => "2026",
            Self::NearFuture => "~2031",
        }
    }

    pub const fn epistemic_note(&self) -> &'static str {
        match self {
            Self::Palaeo => "~10,000 years ago: Country, watercourse, grassland, no colonial structures. Biosphere and terrain, not this made-world kit.",
            Self::Pastoral => "~1926 pastoral commons: timber rails, unsealed oval, windpump, timber pavilion. No PV, no microgrid.",
            Self::Recent => "~2016 regional showground: sheds, toilets, diesel or grid spur, sports lighting, limited ablutions.",
            Self::Present => "2026 as-found place plus already-built instances. Hypothetical kit upgrades are not claimed until a civics:Place record admits them.",
            Self::NearFuture => "~2031 hypothetical Civics Kit upgrades on the same real place (hot showers, laundry, PV, community battery, microgrid, kitchen, databox, powered bays) — pending D08 quote & steward consent.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum InspectorTab {
    #[default]
    Artefact,
    Noticeboard,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoticeboardEntry {
    pub id: String,
    pub category: String,
    pub title: String,
    pub schedule: String,
    pub detail: String,
    pub facility_slug: String,
}

pub fn default_noticeboard_entries() -> Vec<NoticeboardEntry> {
    vec![
        NoticeboardEntry {
            id: "meal-roster".into(),
            category: "Shared Kitchen".into(),
            title: "Shared Kitchen Meal Roster".into(),
            schedule: "Daily 18:00 · Community Kitchen Block".into(),
            detail: "Evening community cook-up on the solar-supported kitchen block. Neighbours & travellers share prep, wash-up, and garden surplus drop-off.".into(),
            facility_slug: "community-kitchen-block".into(),
        },
        NoticeboardEntry {
            id: "showers-laundry".into(),
            category: "Dignity Bays".into(),
            title: "Solar Shower & Laundry Bays Open".into(),
            schedule: "06:00–21:00 · Ablution & Laundry Blocks".into(),
            detail: "Hot showers and shared washers supplied by rooftop PV + LiFePO4 battery bank; greywater routes into the reed-bed wetland loop.".into(),
            facility_slug: "community-ablution-block".into(),
        },
        NoticeboardEntry {
            id: "tool-roll-lend".into(),
            category: "Commons Workshop".into(),
            title: "Workshop Tool-Roll Lend".into(),
            schedule: "08:00–17:30 · Commons Rig Workshop".into(),
            detail: "Sign-out board for the Solar & Workshop Tool Roll, torque wrenches, tyre inflator, and 12V/48V Anderson continuity checks.".into(),
            facility_slug: "community-noticeboard".into(),
        },
        NoticeboardEntry {
            id: "reed-orchard-bee".into(),
            category: "Ecosystem Loop".into(),
            title: "Reed-Bed & Orchard Working Bee".into(),
            schedule: "Saturday 08:30 · Wetland & Orchard".into(),
            detail: "Check drip lines along the orchard fruit trees, clear wetland intake screens, and top-dress beds with vermicast from the worm farm.".into(),
            facility_slug: "reed-bed-wetland".into(),
        },
        NoticeboardEntry {
            id: "project-connect".into(),
            category: "Community Mesh".into(),
            title: "Project Connect Mesh Node Status".into(),
            schedule: "Online · Off-Grid PV + Radio Mast".into(),
            detail: "Local-first mesh uplink and edge databox active on independent PV + battery; serves offline field guides and noticeboard sync without surveillance tracking.".into(),
            facility_slug: "project-connect-node".into(),
        },
    ]
}
