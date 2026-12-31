// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Hierarchical World-to-Cosmos OCS Frame Tree (`LocalEnu` .. `GalacticCosmos`).

use super::origin::{
    cotter_datum_anchor, geodetic_to_ecef_m, OcsGalacticPose64, ScaleRegime, WorldPos64,
    COTTER_DATUM_ELEV_AHD_M, COTTER_DATUM_LAT_DEG, COTTER_DATUM_LON_DEG,
    HELIOCENTRIC_TO_GALACTIC_M, LOCAL_TO_PLANETARY_M, PLANETARY_TO_HELIOCENTRIC_M,
};
use serde::{Deserialize, Serialize};

/// Single node in the hierarchical World-to-Cosmos OCS Frame Tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OcsFrameNode {
    pub id: String,
    pub label: String,
    pub usri: String,
    pub regime: ScaleRegime,
    pub parent_id: Option<String>,
    pub origin_world: WorldPos64,
    /// Optional lossless split-precision Galactic pose (`i64` coarse cell + sub-mm residual).
    #[serde(default)]
    pub pose_galactic: Option<OcsGalacticPose64>,
    pub velocity_m_s: Option<[f64; 3]>,
    pub geodetic_deg: Option<[f64; 3]>,
    pub radius_m: f64,
    pub min_altitude_m: f64,
    pub max_altitude_m: f64,
}

/// Hierarchical World-to-Cosmos OCS Frame Tree bridging LocalEnu -> PlanetaryWgs84 -> HeliocentricIcrf -> GalacticCosmos.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct OcsFrameTree {
    pub epoch_tdb: String,
    pub nodes: Vec<OcsFrameNode>,
}

impl OcsFrameTree {
    pub fn new(epoch_tdb: impl Into<String>) -> Self {
        Self {
            epoch_tdb: epoch_tdb.into(),
            nodes: Vec::new(),
        }
    }

    pub fn add_node(&mut self, node: OcsFrameNode) {
        self.nodes.push(node);
    }

    pub fn get(&self, id: &str) -> Option<&OcsFrameNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn children(&self, parent_id: &str) -> Vec<&OcsFrameNode> {
        self.nodes
            .iter()
            .filter(|n| n.parent_id.as_deref() == Some(parent_id))
            .collect()
    }

    pub fn nodes_in_regime(&self, regime: ScaleRegime) -> Vec<&OcsFrameNode> {
        self.nodes.iter().filter(|n| n.regime == regime).collect()
    }

    /// Walk upward from `id` to the root frame (cycle-safe, bounded by node count).
    pub fn ancestors(&self, id: &str) -> Vec<&OcsFrameNode> {
        let mut chain = Vec::new();
        let mut cursor = self.get(id);
        let mut steps = 0;
        while let Some(node) = cursor {
            chain.push(node);
            steps += 1;
            if steps > self.nodes.len() {
                break;
            }
            cursor = node.parent_id.as_deref().and_then(|pid| self.get(pid));
        }
        chain
    }

    /// Canonical Webizen World-to-Cosmos frame tree anchored on JPL Horizons DE441 (2026-11-16 TDB)
    /// and the four SE Australian bioregions + Canberra public reference catchment.
    pub fn default_webizen_cosmos() -> Self {
        let mut tree = Self::new("2026-11-16T00:00:00Z");

        // GalacticCosmos root
        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:milky-way".into(),
            label: "Milky Way Galactic Cosmos".into(),
            usri: "urn:omni:v1:physical:observable:standard:cosmos:galactic".into(),
            regime: ScaleRegime::GalacticCosmos,
            parent_id: None,
            origin_world: WorldPos64::zero(),
            pose_galactic: Some(OcsGalacticPose64::zero()),
            velocity_m_s: None,
            geodetic_deg: None,
            radius_m: 5.0e20,
            min_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
            max_altitude_m: f64::INFINITY,
        });

        // HeliocentricIcrf (JPL Horizons DE441, JD 2461360.5 = 2026-Nov-16 00:00:00 TDB)
        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:sun".into(),
            label: "Sun (Sol)".into(),
            usri: "urn:omni:v1:physical:observable:standard:sun:icrf".into(),
            regime: ScaleRegime::HeliocentricIcrf,
            parent_id: Some("did:q42:cosmos:milky-way".into()),
            origin_world: WorldPos64::zero(),
            pose_galactic: Some(OcsGalacticPose64::zero()),
            velocity_m_s: Some([0.0, 0.0, 0.0]),
            geodetic_deg: None,
            radius_m: 695_700_000.0,
            min_altitude_m: PLANETARY_TO_HELIOCENTRIC_M,
            max_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
        });

        let earth_icrf = WorldPos64::new(
            88_500_030_005.589_98,
            108_798_923_991.076_6,
            47_161_666_865.260_02,
        );
        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:earth".into(),
            label: "Earth (WGS84 / JPL 399)".into(),
            usri: "urn:omni:v1:physical:observable:standard:earth:wgs84".into(),
            regime: ScaleRegime::HeliocentricIcrf,
            parent_id: Some("did:q42:cosmos:sun".into()),
            origin_world: earth_icrf,
            pose_galactic: Some(OcsGalacticPose64::from_local_enu_m(earth_icrf.to_array(), 0.0)),
            velocity_m_s: Some([-24_365.727_941_551_98, 16_238.386_443_689_1, 7_038.046_127_295_474]),
            geodetic_deg: None,
            radius_m: 6_371_010.0,
            min_altitude_m: LOCAL_TO_PLANETARY_M,
            max_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
        });

        // Packed Horizons 301 @ 500@399, epoch 2026-11-16T00:00:00Z JD 2461360.5 (km→m ICRF).
        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:moon".into(),
            label: "Moon (Luna / JPL 301)".into(),
            usri: "urn:omni:v1:physical:observable:standard:moon:icrf".into(),
            regime: ScaleRegime::HeliocentricIcrf,
            parent_id: Some("did:q42:cosmos:earth".into()),
            origin_world: WorldPos64::new(
                241_295_645.756_724_5,
                -291_327_786.475_145_2,
                -138_211_424.169_816_4,
            ),
            pose_galactic: Some(OcsGalacticPose64::from_local_enu_m(
                [241_295_645.756_724_5, -291_327_786.475_145_2, -138_211_424.169_816_4],
                0.0,
            )),
            velocity_m_s: Some([
                757.265_235_993_818_1,
                519.840_959_176_641_1,
                314.570_439_212_635_4,
            ]),
            geodetic_deg: None,
            radius_m: 1_737_400.0,
            min_altitude_m: PLANETARY_TO_HELIOCENTRIC_M,
            max_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
        });

        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:mars".into(),
            label: "Mars (JPL 499)".into(),
            usri: "urn:omni:v1:physical:observable:standard:mars:icrf".into(),
            regime: ScaleRegime::HeliocentricIcrf,
            parent_id: Some("did:q42:cosmos:sun".into()),
            origin_world: WorldPos64::new(
                -72_391_939_208.309_78,
                208_026_428_048.865_2,
                97_369_318_095.567_12,
            ),
            pose_galactic: Some(OcsGalacticPose64::from_local_enu_m(
                [-72_391_939_208.309_78, 208_026_428_048.865_2, 97_369_318_095.567_12],
                0.0,
            )),
            velocity_m_s: Some([
                -22_190.850_396_625_03,
                -4_969.050_404_339_35,
                -1_680.704_404_674_567,
            ]),
            geodetic_deg: None,
            radius_m: 3_389_920.0,
            min_altitude_m: PLANETARY_TO_HELIOCENTRIC_M,
            max_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
        });

        // Packed Horizons -143205 @ 500@10, epoch 2026-11-16T00:00:00Z JD 2461360.5 (km→m ICRF).
        tree.add_node(OcsFrameNode {
            id: "did:q42:cosmos:orbital-roadster-exhibit".into(),
            label: "Starman Roadster exhibit (heliocentric dummy-payload homage)".into(),
            usri: "urn:omni:v1:physical:observable:standard:sol:orbital-roadster-exhibit".into(),
            regime: ScaleRegime::HeliocentricIcrf,
            parent_id: Some("did:q42:cosmos:sun".into()),
            origin_world: WorldPos64::new(
                198_522_702_615.152_5,
                58_694_433_521.338_97,
                29_199_239_553.388_43,
            ),
            pose_galactic: Some(OcsGalacticPose64::from_local_enu_m(
                [198_522_702_615.152_5, 58_694_433_521.338_97, 29_199_239_553.388_43],
                0.0,
            )),
            velocity_m_s: Some([
                -13_257.190_983_762_39,
                18_856.615_782_065_88,
                8_297.467_650_146_531,
            ]),
            geodetic_deg: None,
            radius_m: 4.0,
            min_altitude_m: PLANETARY_TO_HELIOCENTRIC_M,
            max_altitude_m: HELIOCENTRIC_TO_GALACTIC_M,
        });

        // PlanetaryWgs84 SE Australian bioregions from data/ewm/gis/bioregions-se-au.json
        let bioregions = [
            (
                "did:q42:bioregion:northern-rivers-coastal",
                "Northern Rivers & Far North Coast (NSW)",
                -28.59,
                153.41,
                575.0,
                55_000.0,
            ),
            (
                "did:q42:bioregion:sydney-basin-sandstone",
                "Sydney Basin Sandstone Plateaus & Coastal Gorges",
                -33.80,
                150.80,
                625.0,
                75_000.0,
            ),
            (
                "did:q42:bioregion:snowy-mountains-alpine",
                "Snowy Mountains, Australian Alps & Monaro Tablelands",
                -35.95,
                148.625,
                1339.0,
                95_000.0,
            ),
            (
                "did:q42:bioregion:victorian-central-highlands",
                "Victorian Central Highlands & Yarra-Goulburn Catchments",
                -37.575,
                145.825,
                845.0,
                65_000.0,
            ),
        ];
        for (id, label, lat, lon, alt, radius_m) in bioregions {
            let ecef = geodetic_to_ecef_m(lat, lon, alt);
            tree.add_node(OcsFrameNode {
                id: id.into(),
                label: label.into(),
                usri: "urn:omni:v1:physical:observable:standard:earth:wgs84".into(),
                regime: ScaleRegime::PlanetaryWgs84,
                parent_id: Some("did:q42:cosmos:earth".into()),
                origin_world: ecef,
                pose_galactic: Some(OcsGalacticPose64::from_local_enu_m(ecef.to_array(), 0.0)),
                velocity_m_s: None,
                geodetic_deg: Some([lat, lon, alt]),
                radius_m,
                min_altitude_m: LOCAL_TO_PLANETARY_M,
                max_altitude_m: PLANETARY_TO_HELIOCENTRIC_M,
            });
        }

        // LocalEnu anchor: unified Cotter Reserve / Confluence GDA2020/AHD datum
        let cotter = cotter_datum_anchor();
        let cotter_ecef = cotter.anchor_ecef_m();
        tree.add_node(OcsFrameNode {
            id: "canberra-public-reference".into(),
            label: "Cotter Reserve / Southern Tablelands Catchment (Local ENU)".into(),
            usri: "urn:omni:v1:physical:observable:standard:earth:wgs84".into(),
            regime: ScaleRegime::LocalEnu,
            parent_id: Some("did:q42:bioregion:snowy-mountains-alpine".into()),
            origin_world: WorldPos64::new(cotter_ecef.x, cotter_ecef.y, cotter_ecef.z),
            pose_galactic: Some(OcsGalacticPose64::from_local_enu_m(
                [cotter_ecef.x, cotter_ecef.y, cotter_ecef.z],
                0.0,
            )),
            velocity_m_s: None,
            geodetic_deg: Some([
                COTTER_DATUM_LAT_DEG,
                COTTER_DATUM_LON_DEG,
                COTTER_DATUM_ELEV_AHD_M,
            ]),
            radius_m: 300.0,
            min_altitude_m: 1.0e-2,
            max_altitude_m: LOCAL_TO_PLANETARY_M,
        });

        tree
    }
}
