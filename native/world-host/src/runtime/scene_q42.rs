//! Woodland scene graph from admitted Q42VOL v4 CBOR-LD SuperBlocks of NQuins.
//! Turtle is the producer source. Visitors never read the Q42 file.
//! This module never fetches scene.json.
use super::instances::Placement;
use super::knowledge::{QuinIndex, REL};
use super::textures::Texture;
use super::{Asset, Scene, Water};
use qualia_core_db::q42::q42_volume::WasmSliceQ42Reader;
use qualia_poet_host::PoetSnapshot;
use std::collections::BTreeMap;

const SCENE_WORLD: &str = "https://webizen.au/scene/world";
const SCENE_ASSET: &str = "https://webizen.au/scene/asset";
const SCENE_PLACEMENT: &str = "https://webizen.au/scene/placement";
const SCENE_TEXTURE: &str = "https://webizen.au/scene/texture";
const SCENE_HYDROLOGY: &str = "https://webizen.au/scene/hydrology";
const SCENE_HYDROLOGY_OBSTACLE: &str = "https://webizen.au/scene/hydrology/obstacle";

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub(crate) struct WaterHydrologyConfig {
    pub(crate) regime: String,
    pub(crate) profile: String,
    pub(crate) flow_angle_rad: Option<f32>,
    pub(crate) colour_rgba: [f32; 4],
    pub(crate) wave_amplitude: f32,
    pub(crate) wave_frequency: f32,
    pub(crate) quality_tier: u32,
    pub(crate) emf_band_id: u32,
    pub(crate) stokes_polarizer_gain: f32,
    pub(crate) stokes_analyzer_angle_rad: f32,
    pub(crate) weather: [f32; 4],
    pub(crate) cascade: [f32; 3],
    pub(crate) obstacles_packed: Vec<f32>,
    #[serde(default)]
    pub(crate) optics_emf_bytes: usize,
    #[serde(default)]
    pub(crate) optics_emf_bricks: u32,
    #[serde(default)]
    pub(crate) derived_water_temp_c: f32,
    #[serde(default)]
    pub(crate) derived_salinity_psu: f32,
    #[serde(default)]
    pub(crate) optics_emf_raw: Vec<u8>,
}

pub struct SceneGraph {
    pub scene: Scene,
    pub water_url: String,
    pub water_sha256: String,
    pub logic_url: Option<String>,
}

pub fn from_host(host: &PoetSnapshot) -> Result<SceneGraph, String> {
    from_index(&QuinIndex::from_host(host)?)
}

fn quin_index_from_q42_bytes(bytes: &[u8]) -> Result<QuinIndex, String> {
    let reader = WasmSliceQ42Reader::open(bytes).map_err(|e| e.to_string())?;
    if !reader.is_unified_volume() || reader.version() != 4 {
        return Err("Expected native Q42VOL v4 graph volume".into());
    }
    let quins = reader.collect_all_quins().map_err(|e| e.to_string())?;
    if quins.is_empty() || quins.len() > 50_000 {
        return Err("Q42 graph volume exceeds host budget".into());
    }
    let mut names = BTreeMap::new();
    let mut scratch = vec![0; 1024 * 1024];
    let mut text = vec![0; 65536];
    for q in &quins {
        for hash in [q.subject, q.predicate, q.object] {
            if names.contains_key(&hash) {
                continue;
            }
            let n = reader
                .lookup_lexicon_hash_into(hash, &mut scratch, &mut text)
                .map_err(|e| e.to_string())?
                .ok_or("Missing native Q42 lexical term")?;
            names.insert(
                hash,
                std::str::from_utf8(&text[..n])
                    .map_err(|e| e.to_string())?
                    .to_string(),
            );
        }
    }
    let mut index: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for q in &quins {
        index
            .entry((names[&q.subject].clone(), names[&q.predicate].clone()))
            .or_default()
            .push(names[&q.object].clone());
    }
    Ok(QuinIndex {
        index,
        rows: quins.len(),
    })
}

fn from_index(index: &QuinIndex) -> Result<SceneGraph, String> {
    let world = index.subject_of_kind(SCENE_WORLD)?;
    let schema = index.text(&world, "schema")?;
    if schema != "webizen.native-world/v1" {
        return Err("Unsupported native world scene schema".into());
    }
    let mut assets = Vec::new();
    for uri in index.rel(&world, "hasAsset") {
        let kind = index
            .many(&uri, &format!("{REL}kind"))
            .into_iter()
            .next()
            .unwrap_or_default();
        if kind != SCENE_ASSET {
            return Err("Scene hasAsset must name an asset".into());
        }
        let index_n = index.u64(&uri, "index").unwrap_or(0);
        let colour = index.f32x4(&uri, ["colourR", "colourG", "colourB", "colourA"])?;
        let mut placements = Vec::new();
        for p_uri in index.rel(&uri, "hasPlacement") {
            let p_kind = index
                .many(&p_uri, &format!("{REL}kind"))
                .into_iter()
                .next()
                .unwrap_or_default();
            if p_kind != SCENE_PLACEMENT {
                return Err("Scene hasPlacement must name a placement".into());
            }
            let p_index = index.u64(&p_uri, "index").unwrap_or(0);
            let p_id = index.text(&p_uri, "id")?;
            let valid_from = index
                .many(&p_uri, "https://ns.webcivics.net/plenum#validFromYear")
                .first()
                .and_then(|raw| super::knowledge::lex_text_pub(raw).parse::<i64>().ok());
            let valid_to = index
                .many(&p_uri, "https://ns.webcivics.net/plenum#validToYear")
                .first()
                .and_then(|raw| super::knowledge::lex_text_pub(raw).parse::<i64>().ok());
            if let (Some(fy), Some(ty)) = (valid_from, valid_to) {
                super::instances::register_placement_epoch(&p_id, fy, ty);
            }
            let declared_epistemic = [
                "https://ns.webcivics.net/plenum#epistemicClass",
                "https://ns.civics.au/qualiadb/core#epistemicClass",
                "https://webizen.au/ontology/ocs#epistemicClass",
                "https://webizen.au/relation/epistemicClass",
            ]
            .into_iter()
            .find_map(|pred| {
                index
                    .many(&p_uri, pred)
                    .into_iter()
                    .next()
                    .or_else(|| index.many(&uri, pred).into_iter().next())
                    .map(|raw| super::knowledge::lex_text_pub(&raw))
            });
            let emf_code = [
                "https://ns.civics.au/qualiadb/core#emfSchema134Code",
                "https://webizen.au/relation/emfSchema134Code",
            ]
            .into_iter()
            .find_map(|pred| {
                index
                    .many(&p_uri, pred)
                    .into_iter()
                    .next()
                    .or_else(|| index.many(&uri, pred).into_iter().next())
                    .and_then(|raw| super::knowledge::lex_text_pub(&raw).parse::<u8>().ok())
            });
            let epistemic_class = super::epistemic_grid::resolve_asset_epistemic(
                declared_epistemic.as_deref(),
                emf_code,
            );
            let scenario_branch = [
                "https://ns.webcivics.net/plenum#scenarioBranch",
                "https://webizen.au/relation/scenarioBranch",
            ]
            .into_iter()
            .find_map(|pred| {
                index
                    .many(&p_uri, pred)
                    .into_iter()
                    .next()
                    .or_else(|| index.many(&uri, pred).into_iter().next())
                    .and_then(|raw| {
                        super::epistemic_grid::parse_scenario_branch_token(
                            &super::knowledge::lex_text_pub(&raw),
                        )
                    })
            });
            let parse_opt_f64 = |preds: &[&str]| -> Option<f64> {
                preds.iter().find_map(|pred| {
                    index
                        .many(&p_uri, pred)
                        .into_iter()
                        .next()
                        .and_then(|raw| super::knowledge::lex_text_pub(&raw).parse::<f64>().ok())
                        .filter(|v| v.is_finite())
                })
            };
            let wgs_lat = parse_opt_f64(&[
                "http://www.w3.org/2003/01/geo/wgs84_pos#lat",
                "https://webizen.au/ontology/ocs#wgs84LatDeg",
                "https://webizen.au/relation/latDeg",
            ]);
            let wgs_lon = parse_opt_f64(&[
                "http://www.w3.org/2003/01/geo/wgs84_pos#long",
                "https://webizen.au/ontology/ocs#wgs84LonDeg",
                "https://webizen.au/relation/lonDeg",
            ]);
            let wgs_elev = parse_opt_f64(&[
                "https://webizen.au/ontology/ocs#wgs84AltM",
                "https://webizen.au/relation/elevM",
            ]);
            let wgs84 = match (wgs_lat, wgs_lon) {
                (Some(lat), Some(lon)) => Some([
                    lat,
                    lon,
                    wgs_elev.unwrap_or(super::ocs_frames::COTTER_DATUM_ELEV_AHD_M),
                ]),
                _ => None,
            };
            let ocs_frame_id = [
                "https://webizen.au/ontology/ocs#frameId",
                "https://webizen.au/relation/ocsFrameId",
            ]
            .into_iter()
            .find_map(|pred| {
                index
                    .many(&p_uri, pred)
                    .into_iter()
                    .next()
                    .map(|raw| super::knowledge::lex_text_pub(&raw))
                    .filter(|s| !s.is_empty())
            });
            let local_offset = index.f64x3(&p_uri, "translation").ok();
            #[cfg(target_arch = "wasm32")]
            let (anchor_lat, anchor_lon) = super::world_grid::active_region_lat_lon();
            #[cfg(not(target_arch = "wasm32"))]
            let (anchor_lat, anchor_lon) = (
                super::ocs_frames::COTTER_DATUM_LAT_DEG,
                super::ocs_frames::COTTER_DATUM_LON_DEG,
            );
            let translation = if let Some([lat, lon, elev]) = wgs84 {
                let projected = super::epistemic_grid::resolve_wgs84_to_local_enu(
                    lat,
                    lon,
                    elev,
                    anchor_lat,
                    anchor_lon,
                    super::ocs_frames::COTTER_DATUM_ELEV_AHD_M,
                );
                match (projected, local_offset) {
                    (Some(proj), Some(off)) => [proj[0] + off[0], proj[1] + off[1], proj[2] + off[2]],
                    (Some(proj), None) => proj,
                    (None, Some(off)) => off,
                    (None, None) => return Err("Placement missing valid translation or WGS84".into()),
                }
            } else {
                match local_offset {
                    Some(off) => off,
                    None => index.f64x3(&p_uri, "translation")?,
                }
            };
            let derived_wgs84 = wgs84.or_else(|| {
                if !translation.iter().all(|v| v.is_finite()) {
                    return None;
                }
                let anchor = super::epistemic_grid::OcsGridAnchor::new(
                    anchor_lat,
                    anchor_lon,
                    super::ocs_frames::COTTER_DATUM_ELEV_AHD_M,
                    18,
                );
                let (lat, lon) = anchor.local_xz_to_wgs84(translation[0], translation[2]);
                Some([lat, lon, super::ocs_frames::COTTER_DATUM_ELEV_AHD_M + translation[1]])
            });
            super::epistemic_grid::register_placement_semantics(
                super::epistemic_grid::PlacementSemanticRecord {
                    placement_id: p_id.clone(),
                    epistemic_class,
                    scenario_branch,
                    valid_from_year: valid_from,
                    valid_to_year: valid_to,
                    wgs84: derived_wgs84,
                    ocs_frame_id,
                    parent_socket: None,
                },
            );
            placements.push((
                p_index,
                Placement {
                    id: p_id,
                    translation,
                    rotation: index.f64x4(
                        &p_uri,
                        ["rotationX", "rotationY", "rotationZ", "rotationW"],
                    )?,
                    scale: index.f64x3(&p_uri, "scale")?,
                },
            ));
        }
        placements.sort_by_key(|(n, _)| *n);
        assets.push((
            index_n,
            Asset {
                id: index.text(&uri, "id")?,
                url: index.text(&uri, "url")?,
                sha256: index.text(&uri, "sha256")?,
                colour,
                placements: placements.into_iter().map(|(_, v)| v).collect(),
            },
        ));
    }
    assets.sort_by_key(|(n, _)| *n);
    if assets.is_empty() || assets.len() > 512 {
        return Err("Unsupported native world artifact manifest".into());
    }
    let mut textures = Vec::new();
    for uri in index.rel(&world, "hasTexture") {
        let kind = index
            .many(&uri, &format!("{REL}kind"))
            .into_iter()
            .next()
            .unwrap_or_default();
        if kind != SCENE_TEXTURE {
            return Err("Scene hasTexture must name a texture".into());
        }
        let index_n = index.u64(&uri, "index").unwrap_or(0);
        textures.push((
            index_n,
            Texture {
                url: index.text(&uri, "url")?,
                sha256: index.text(&uri, "sha256")?,
                mime_type: index.text(&uri, "mimeType")?,
                role: index.u64(&uri, "role").unwrap_or(0) as u8,
                cutoff: index.number(&uri, "cutoff").ok().map(|n| n as f32),
            },
        ));
    }
    textures.sort_by_key(|(n, _)| *n);
    Ok(SceneGraph {
        scene: Scene {
            schema,
            assets: assets.into_iter().map(|(_, v)| v).collect(),
            textures: textures.into_iter().map(|(_, v)| v).collect(),
            water: None,
            triangle_count: index.u64(&world, "triangleCount").ok(),
            vertex_count: index.u64(&world, "vertexCount").ok(),
            expanded_triangle_count: None,
        },
        water_url: index.text(&world, "waterGeometry")?,
        water_sha256: index.text(&world, "waterSha256")?,
        logic_url: index
            .text(&world, "hasLogicVolume")
            .ok()
            .filter(|url| !url.is_empty()),
    })
}

fn decode_water_mesh_10d(container_10d: &[u8]) -> Result<(Vec<f32>, Vec<u32>), String> {
    let mesh = qualia_core_db::render::compile_10d::decode_10d_mesh(container_10d)
        .map_err(|e| format!("Invalid .10d water surface geometry: {e:?}"))?;
    if mesh.positions.len() < 3 || mesh.triangles.is_empty() {
        return Err("Water .10d surface geometry is empty".into());
    }
    let mut positions = Vec::with_capacity(mesh.positions.len() * 3);
    for p in &mesh.positions {
        if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
            return Err("Water .10d vertex position is not finite".into());
        }
        positions.extend_from_slice(p);
    }
    let mut indices = Vec::with_capacity(mesh.triangles.len() * 3);
    for tri in &mesh.triangles {
        indices.extend_from_slice(tri);
    }
    Ok((positions, indices))
}

fn hydrology_from_q42_bytes(
    bytes: &[u8],
    optics_emf_raw: Vec<u8>,
    optics_emf_bricks: u32,
    derived_water_temp_c: f32,
    derived_salinity_psu: f32,
) -> Result<WaterHydrologyConfig, String> {
    let index = quin_index_from_q42_bytes(bytes)?;
    let root = index.subject_of_kind(SCENE_HYDROLOGY)?;
    let schema = index.text(&root, "schema")?;
    if schema != "webizen.aqua-hydrology/v1" {
        return Err("Unsupported water hydrology Q42 schema".into());
    }
    let regime = index.text(&root, "regime").unwrap_or_else(|_| "river".into());
    let profile = index
        .text(&root, "profile")
        .unwrap_or_else(|_| "eucalyptus_blackwater".into());
    let flow_angle_rad = index.number(&root, "flowAngleRad").ok().map(|v| v as f32);
    let colour_rgba = index
        .f32x4(&root, ["colourR", "colourG", "colourB", "colourA"])
        .unwrap_or([0.11, 0.16, 0.09, 0.66]);
    let wave_amplitude = index
        .number(&root, "waveAmplitude")
        .map(|v| v as f32)
        .unwrap_or(0.048);
    let wave_frequency = index
        .number(&root, "waveFrequency")
        .map(|v| v as f32)
        .unwrap_or(2.15);
    let quality_tier = index.u64(&root, "qualityTier").unwrap_or(2) as u32;
    let emf_band_id = index.u64(&root, "emfBandId").unwrap_or(0) as u32;
    let stokes_polarizer_gain = index
        .number(&root, "stokesPolarizerGain")
        .map(|v| v as f32)
        .unwrap_or(0.34);
    let stokes_analyzer_angle_rad = index
        .number(&root, "stokesAnalyzerAngleRad")
        .map(|v| v as f32)
        .unwrap_or(0.7854);
    let weather = [
        index.number(&root, "rainIntensity").unwrap_or(0.0) as f32,
        index.number(&root, "windSpeedMs").unwrap_or(3.1) as f32,
        index.number(&root, "windGustiness").unwrap_or(0.44) as f32,
        index.number(&root, "windAngleRad").unwrap_or(0.58) as f32,
    ];
    let cascade = [
        index.number(&root, "cascadeGain").unwrap_or(1.18) as f32,
        index.number(&root, "plungePoolY").unwrap_or(0.94) as f32,
        index.number(&root, "plungePoolRadiusM").unwrap_or(22.0) as f32,
    ];
    let mut obstacles = Vec::new();
    for obs_uri in index.rel(&root, "hasObstacle") {
        let kind = index
            .many(&obs_uri, &format!("{REL}kind"))
            .into_iter()
            .next()
            .unwrap_or_default();
        if kind != SCENE_HYDROLOGY_OBSTACLE {
            return Err("Hydrology hasObstacle must reference an obstacle subject".into());
        }
        let ord = index.u64(&obs_uri, "index").unwrap_or(0);
        let rec = [
            index.number(&obs_uri, "centerX")? as f32,
            index.number(&obs_uri, "crownY")? as f32,
            index.number(&obs_uri, "centerZ")? as f32,
            index.number(&obs_uri, "halfWidthM")? as f32,
            index.number(&obs_uri, "halfLengthM")? as f32,
            index.number(&obs_uri, "axisX")? as f32,
            index.number(&obs_uri, "axisZ")? as f32,
            index.u64(&obs_uri, "kindId")? as f32,
        ];
        obstacles.push((ord, rec));
    }
    obstacles.sort_by_key(|(ord, _)| *ord);
    obstacles.truncate(8);
    let mut obstacles_packed = Vec::with_capacity(obstacles.len() * 8);
    for (_, rec) in obstacles {
        obstacles_packed.extend_from_slice(&rec);
    }
    let optics_emf_bytes = optics_emf_raw.len();
    Ok(WaterHydrologyConfig {
        regime,
        profile,
        flow_angle_rad,
        colour_rgba,
        wave_amplitude,
        wave_frequency,
        quality_tier,
        emf_band_id,
        stokes_polarizer_gain,
        stokes_analyzer_angle_rad,
        weather,
        cascade,
        obstacles_packed,
        optics_emf_bytes,
        optics_emf_bricks,
        derived_water_temp_c,
        derived_salinity_psu,
        optics_emf_raw,
    })
}

pub fn water_from_bytes(bytes: &[u8]) -> Result<Water, String> {
    if bytes.len() < 8 {
        return Err("Water container is truncated".into());
    }
    if &bytes[..4] == b"QBDL" {
        let bundle = qualia_core_db::bundle::BundleReader::parse(bytes)
            .map_err(|e| format!("Invalid water .hmc bundle: {e}"))?;
        for entry in bundle.entries() {
            if !bundle.verify_entry(&entry.key) {
                return Err(format!("Water .hmc entry SHA-256 mismatch: {}", entry.key));
            }
        }
        let geom_entry = bundle
            .entries()
            .iter()
            .find(|e| e.kind == "10d" || e.key.ends_with(".10d"))
            .ok_or("Water .hmc bundle is missing its .10d geometry entry")?;
        let geom_bytes = bundle
            .get(&geom_entry.key)
            .ok_or("Water .hmc geometry entry slice missing")?;
        let (positions, indices) = decode_water_mesh_10d(geom_bytes)?;
        let (optics_emf_raw, optics_emf_bricks, derived_water_temp_c, derived_salinity_psu) =
            if let Some(emf_slice) = bundle
                .entries()
                .iter()
                .find(|e| e.kind == "emf" || e.key.ends_with(".emf"))
                .and_then(|e| bundle.get(&e.key))
            {
                let mut validator =
                    qualia_core_db::render::portal_water_state::PortalWaterState::default();
                let receipt = validator
                    .admit_emf_optics_envelope(emf_slice)
                    .map_err(|e| format!("Invalid water .hmc Q42EMF64 optics envelope: {e}"))?;
                (
                    emf_slice.to_vec(),
                    receipt.entry_count,
                    receipt.derived_temp_c,
                    receipt.derived_salinity_psu,
                )
            } else {
                (Vec::new(), 0, 14.0, 0.12)
            };
        let hydrology = if let Some(q42_entry) = bundle
            .entries()
            .iter()
            .find(|e| e.kind == "q42" || e.key.ends_with(".q42"))
        {
            let q42_bytes = bundle
                .get(&q42_entry.key)
                .ok_or("Water .hmc hydrology Q42 slice missing")?;
            Some(hydrology_from_q42_bytes(
                q42_bytes,
                optics_emf_raw,
                optics_emf_bricks,
                derived_water_temp_c,
                derived_salinity_psu,
            )?)
        } else {
            None
        };
        return Ok(Water {
            positions,
            indices,
            hydrology,
        });
    }
    if &bytes[..4] == b"10d\0" {
        let (positions, indices) = decode_water_mesh_10d(bytes)?;
        return Ok(Water {
            positions,
            indices,
            hydrology: None,
        });
    }
    Err("Expected canonical .hmc (QBDL) or .10d water container; legacy raw .bin/WTR1 is retired".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn lush_woodland_water_hmc_decodes_mesh_hydrology_and_obstacles() {
        let hmc_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../eco-intent/cotter-bend-river/dist/variants/lush-woodland-water.hmc");
        let raw = std::fs::read(&hmc_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", hmc_path.display()));
        let water = water_from_bytes(&raw).expect("valid lush-woodland-water.hmc");
        assert_eq!(water.positions.len(), 2567 * 3);
        assert_eq!(water.indices.len(), 4800 * 3);
        let hyd = water.hydrology.expect("embedded hydrology.q42");
        assert_eq!(hyd.regime, "river");
        assert_eq!(hyd.profile, "eucalyptus_blackwater");
        assert_eq!(hyd.quality_tier, 2);
        assert_eq!(hyd.obstacles_packed.len(), 8 * 8);
        assert_eq!(hyd.optics_emf_bytes, 2_103_744);
        assert_eq!(hyd.optics_emf_bricks, 32);
        assert!(hyd.derived_water_temp_c > 20.0 && hyd.derived_water_temp_c < 30.0);
    }

    #[test]
    fn legacy_wtr1_bin_is_rejected_fail_closed() {
        let mut fake = Vec::from(&b"WTR1"[..]);
        fake.extend_from_slice(&9u32.to_le_bytes());
        fake.resize(64, 0);
        assert!(water_from_bytes(&fake).is_err());
    }
}


