//! Seeded core Australian map features, bioregions, coastlines, rivers, highways, and custodial labels.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use super::types::{MapFeature, MarkerAction, RawBiome, RawWgs84};

pub(super) fn seed_core_features() -> Vec<MapFeature> {
    vec![
        MapFeature {
            id: "field-studio".into(),
            title: "Cotter Field Studio & Woodland Camp".into(),
            category: "core_3d_catchment".into(),
            region: "ACT · Cotter Catchment".into(),
            lat: crate::runtime::ocs_frames::COTTER_DATUM_LAT_DEG,
            lon: crate::runtime::ocs_frames::COTTER_DATUM_LON_DEG,
            alt_m: crate::runtime::ocs_frames::COTTER_DATUM_ELEV_AHD_M,
            bounds: Some((-35.3274, 148.9412, -35.3220, 148.9478)),
            osm_elements: Some(1420),
            repo_url: Some("https://github.com/intenteco/cotter-bend-terrain".into()),
            epochs: vec!["Pre-2013".into(), "2013-2026".into(), "2027+".into()],
            note: "Active 600 m LiDAR/DEM 3D valley · S-meander Cotter River · 30+ native species · Solar camper & Passat".into(),
            action: MarkerAction::Cotter3d("field-studio"),
            priority: 100,
        },
        MapFeature {
            id: "community-grounds".into(),
            title: "Cotter Campground & Permissive Commons Grounds".into(),
            category: "core_3d_catchment".into(),
            region: "ACT · Cotter Catchment".into(),
            lat: -35.3235,
            lon: 148.9462,
            alt_m: 533.0,
            bounds: Some((-35.3250, 148.9448, -35.3222, 148.9480)),
            osm_elements: Some(980),
            repo_url: Some("https://github.com/qualia-poiesis/community-grounds-kit".into()),
            epochs: vec!["Pre-2013".into(), "2013-2026".into(), "2027+".into()],
            note: "Streamed Community Grounds terrace · BBQ shelters, rainwater & solar civics kit, riparian Casuarina".into(),
            action: MarkerAction::Cotter3d("community-grounds"),
            priority: 98,
        },
        MapFeature {
            id: "murrumbidgee-corridor".into(),
            title: "Murrumbidgee & Cotter Confluence Corridor".into(),
            category: "core_3d_catchment".into(),
            region: "ACT · Murrumbidgee Corridor".into(),
            lat: -35.3255,
            lon: 148.9516,
            alt_m: 528.0,
            bounds: None,
            osm_elements: Some(860),
            repo_url: Some("https://github.com/intenteco/cotter-bend-river".into()),
            epochs: vec!["Pre-2013".into(), "2013-2026".into(), "2027+".into()],
            note: "Riparian River Red Gum & River She-oak corridor · Alluvial granite river pool".into(),
            action: MarkerAction::Cotter3d("murrumbidgee-corridor"),
            priority: 92,
        },
        MapFeature {
            id: "talbingo-jounama".into(),
            title: "Talbingo & Jounama Alpine Catchment Waypoint".into(),
            category: "core_3d_catchment".into(),
            region: "NSW · Snowy Mountains".into(),
            lat: -35.5850,
            lon: 148.3000,
            alt_m: 545.0,
            bounds: None,
            osm_elements: Some(640),
            repo_url: Some("https://github.com/intenteco/snowy-high-country-terrain".into()),
            epochs: vec!["Pre-2013".into(), "2013-2026".into(), "2027+".into()],
            note: "Snowy Mountains western escarpment & Tumut/Jounama valley corridor".into(),
            action: MarkerAction::Cotter3d("talbingo-jounama"),
            priority: 88,
        },
        MapFeature {
            id: "hist-pass-britannia-1834".into(),
            title: "1834 Pass Britannia & Mt Kosciuszko (Lhotsky Survey)".into(),
            category: "history_1834".into(),
            region: "Australian Alps · 1834–1866".into(),
            lat: -36.4559,
            lon: 148.2636,
            alt_m: 1920.0,
            bounds: None,
            osm_elements: None,
            repo_url: Some("https://github.com/WebCivics/australian-history".into()),
            epochs: vec!["1834-1866".into(), "Pre-2013".into()],
            note: "Dr John Lhotsky March 1834 alpine traverse across Ngarigo Country · Beyond the Limits 3D Exhibit".into(),
            action: MarkerAction::HistoryAlps1834,
            priority: 96,
        },
        MapFeature {
            id: "hist-lake-omeo-kariwon-1835".into(),
            title: "1835 Lake Omeo & Kariwon Plains (Macfarlane / Lhotsky)".into(),
            category: "history_1834".into(),
            region: "East Gippsland High Country · 1834–1866".into(),
            lat: -36.9820,
            lon: 147.6120,
            alt_m: 685.0,
            bounds: Some((-37.04, 147.55, -36.92, 147.68)),
            osm_elements: None,
            repo_url: Some("https://github.com/WebCivics/australian-history".into()),
            epochs: vec!["1834-1866".into(), "Pre-2013".into()],
            note: "history.civics.au Exhibit 01 — Beyond the Limits (1834–1866) historical 3D spatial study & 11 archival GIS plates".into(),
            action: MarkerAction::HistoryAlps1834,
            priority: 97,
        },
    ]
}

pub(super) fn default_biomes() -> Vec<RawBiome> {
    vec![
        RawBiome {
            biome_id: "canberra-basin-temperate-woodland".into(),
            name: "Canberra Basin Temperate Woodland".into(),
            region: "ACT / Southern Tablelands".into(),
            public_character: "Box-Gum Grassy Woodland & riparian Casuarina corridors".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -35.293, lon_deg: 149.126, alt_m: 556.0 },
        },
        RawBiome {
            biome_id: "snowy-high-country-alpine".into(),
            name: "Snowy Mountains High Country".into(),
            region: "NSW / VIC Australian Alps".into(),
            public_character: "Snow Gum subalpine woodland, granite tors & alpine rivers".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -36.4559, lon_deg: 148.2636, alt_m: 1620.0 },
        },
        RawBiome {
            biome_id: "fnq-daintree-wet-tropics".into(),
            name: "Daintree & Wet Tropics Rainforest".into(),
            region: "Far North Queensland".into(),
            public_character: "Gondwanan tropical rainforest, estuaries & reef catchment".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -16.250, lon_deg: 145.418, alt_m: 85.0 },
        },
        RawBiome {
            biome_id: "southeast-coastal-forest".into(),
            name: "Southeast Tall Eucalypt Coastal Forest".into(),
            region: "NSW South Coast / East Gippsland".into(),
            public_character: "Spotted Gum, Mountain Ash & temperate tree-fern gullies".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -36.62, lon_deg: 149.98, alt_m: 110.0 },
        },
        RawBiome {
            biome_id: "murray-darling-riverina".into(),
            name: "Murray-Darling Riverina Floodplains".into(),
            region: "Riverina / Inland Basin".into(),
            public_character: "Ancient River Red Gum billabongs & alluvial plains".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -35.12, lon_deg: 145.85, alt_m: 120.0 },
        },
        RawBiome {
            biome_id: "central-arid-rangelands".into(),
            name: "Central Ranges & Red Centre Desert".into(),
            region: "NT / Central Australia".into(),
            public_character: "Ghost Gum gorges, spinifex ranges & ephemeral desert creeks".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -23.70, lon_deg: 133.88, alt_m: 580.0 },
        },
        RawBiome {
            biome_id: "jarrah-karri-southwest".into(),
            name: "Southwest Jarrah & Karri Woodland".into(),
            region: "Southwest Western Australia".into(),
            public_character: "Biodiversity hotspot tall forest & Indian Ocean coast".into(),
            wgs84_anchor: RawWgs84 { lat_deg: -33.95, lon_deg: 115.65, alt_m: 140.0 },
        },
    ]
}

// Vector coastline & borders so continent geometry is crisp at every zoom even while tiles stream.
pub(super) const AUS_MAINLAND_COAST: &[(f64, f64)] = &[
    (-10.7, 142.5), (-12.3, 143.2), (-14.5, 144.6), (-16.9, 145.8), (-19.3, 146.8),
    (-21.1, 149.2), (-23.8, 151.3), (-25.3, 153.1), (-27.4, 153.2), (-28.6, 153.6),
    (-31.4, 152.9), (-32.9, 151.8), (-33.9, 151.3), (-35.1, 150.8), (-37.5, 149.9),
    (-37.8, 148.5), (-38.9, 146.4), (-38.3, 144.9), (-38.9, 143.5), (-38.4, 141.6),
    (-37.0, 139.8), (-35.6, 138.6), (-34.9, 138.5), (-35.2, 136.9), (-33.0, 137.8),
    (-34.7, 135.5), (-32.1, 133.7), (-31.5, 131.1), (-31.7, 129.0), (-32.2, 126.0),
    (-33.9, 123.5), (-33.9, 121.9), (-35.0, 117.9), (-34.4, 115.1), (-33.3, 115.6),
    (-32.0, 115.7), (-28.8, 114.6), (-25.9, 113.5), (-21.8, 114.1), (-20.3, 118.6),
    (-18.0, 122.2), (-16.4, 123.0), (-14.8, 125.0), (-13.8, 126.8), (-14.9, 129.7),
    (-12.5, 130.8), (-11.3, 132.2), (-12.2, 136.7), (-14.3, 135.8), (-15.7, 137.0),
    (-17.5, 139.6), (-17.5, 140.9), (-15.5, 141.4), (-12.6, 141.7), (-10.7, 142.5),
];

pub(super) const TAS_COAST: &[(f64, f64)] = &[
    (-40.7, 144.7), (-41.1, 146.5), (-40.8, 148.0), (-42.1, 148.3), (-43.2, 147.9),
    (-43.6, 146.0), (-42.2, 145.2), (-40.7, 144.7),
];

pub(super) const STATE_BORDERS: &[&[(f64, f64)]] = &[
    &[(-14.9, 129.0), (-31.7, 129.0)],
    &[(-26.0, 129.0), (-26.0, 138.0)],
    &[(-16.5, 138.0), (-26.0, 138.0)],
    &[(-26.0, 141.0), (-34.0, 141.0), (-38.05, 141.0)],
    &[(-29.0, 141.0), (-29.0, 149.0), (-28.6, 150.3), (-28.2, 153.5)],
    &[(-34.0, 141.0), (-34.8, 143.2), (-36.0, 144.8), (-36.1, 146.9), (-36.8, 148.2), (-37.5, 150.0)],
];

pub(super) const RIVER_POLYLINES: &[(&str, &[(f64, f64)])] = &[
    ("Cotter River", &[
        (-35.64, 148.83), (-35.48, 148.83), (-35.38, 148.89),
        (-35.331, 148.938), (-35.3247, 148.9445), (-35.322, 148.9516),
    ]),
    ("Murrumbidgee River", &[
        (-35.95, 148.62), (-36.22, 149.13), (-35.56, 149.09), (-35.322, 148.9516),
        (-35.00, 148.60), (-35.11, 147.37), (-34.72, 146.05), (-34.58, 144.85), (-34.73, 143.22),
    ]),
    ("Murray River", &[
        (-36.45, 148.26), (-36.08, 146.91), (-36.12, 144.75), (-35.34, 143.56),
        (-34.18, 142.16), (-34.01, 140.75), (-34.42, 139.61), (-35.55, 138.88),
    ]),
    ("Snowy River", &[
        (-36.46, 148.28), (-36.42, 148.62), (-36.85, 148.44), (-37.35, 148.38), (-37.80, 148.53),
    ]),
    ("Darling River", &[
        (-28.55, 149.05), (-30.00, 146.85), (-30.09, 145.94), (-31.56, 143.38),
        (-32.39, 142.42), (-34.11, 141.91),
    ]),
];

pub(super) const HIGHWAY_CORRIDORS: &[(&str, &[(f64, f64)])] = &[
    ("M31 Hume Hwy", &[
        (-33.87, 151.20), (-34.48, 150.42), (-34.75, 149.72), (-34.84, 148.91),
        (-35.11, 147.37), (-36.08, 146.91), (-36.38, 146.31), (-37.81, 144.96),
    ]),
    ("A25 Barton & Federal Hwy", &[
        (-34.75, 149.72), (-35.28, 149.13), (-34.84, 148.91),
    ]),
    ("B23 Monaro & Snowy Hwy", &[
        (-35.28, 149.13), (-35.99, 149.14), (-36.23, 149.13), (-36.41, 148.62),
        (-36.45, 148.26), (-36.20, 147.90),
    ]),
    ("B500 Great Alpine Rd", &[
        (-36.36, 146.32), (-36.73, 146.96), (-36.99, 147.18), (-37.10, 147.60), (-37.83, 147.63),
    ]),
    ("M1 / A1 Pacific & Bruce Hwy", &[
        (-33.87, 151.21), (-32.93, 151.78), (-31.43, 152.91), (-28.64, 153.61),
        (-27.47, 153.03), (-23.38, 150.51), (-19.26, 146.82), (-16.92, 145.77),
    ]),
    ("B100 Great Ocean & Princes Hwy", &[
        (-37.81, 144.96), (-38.15, 144.36), (-38.75, 143.67), (-38.38, 142.48),
        (-37.83, 140.78), (-34.93, 138.60),
    ]),
    ("A87 Stuart Hwy", &[
        (-34.93, 138.60), (-32.49, 137.76), (-29.01, 134.75), (-23.70, 133.88),
        (-19.65, 134.19), (-14.47, 132.26), (-12.46, 130.84),
    ]),
];

pub(super) const HISTORY_1834_TRACKS: &[(&str, &[(f64, f64)])] = &[
    ("Lhotsky 1834 Alpine Traverse", &[
        (-35.28, 149.13), (-35.55, 149.15), (-36.23, 149.13),
        (-36.44, 148.83), (-36.46, 148.26),
    ]),
    ("Macfarlane 1835 Omeo Track", &[
        (-36.23, 149.13), (-36.68, 148.55), (-36.98, 147.61), (-37.10, 147.59),
    ]),
];

pub(super) const CUSTODIAL_COUNTRY_LABELS: &[(&str, f64, f64)] = &[
    ("Ngunnawal Country", -35.28, 149.02),
    ("Ngarigo Country", -36.32, 148.72),
    ("Dhudhuroa & Jaitmatang Country", -36.88, 147.52),
    ("Gunaikurnai Country", -37.85, 147.55),
    ("Wiradjuri Country", -33.90, 147.40),
    ("Wurundjeri Country", -37.72, 145.05),
    ("Gadigal & Eora Country", -33.85, 151.18),
    ("Turrbal & Jagera Country", -27.46, 152.98),
    ("Gimuy Walubara Yidinji Country", -16.92, 145.74),
    ("Whadjuk Noongar Country", -31.95, 115.86),
    ("Arrernte Country", -23.70, 133.88),
    ("Palawa Country", -42.15, 146.60),
];
