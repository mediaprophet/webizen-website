// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Era vehicle specs, place coordinate lookup, digest-verified community grounds streaming
//! (`VerifiedSha256`), and safe visit landing math.

#![allow(unused_imports)]

use super::super::*;
use super::prelude::*;
use super::*;
use crate::runtime::verified_digest::{VerifiedDigestError, VerifiedSha256};
use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    /// Runtime-loaded Community Grounds asset digests populated from
    /// `data/ewm/cartridges/cotter-vehicles-and-grounds.q42.yaml` (no compile-time pins).
    static COMMUNITY_GROUNDS_PIN_MAP: RefCell<BTreeMap<String, String>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Registers runtime Community Grounds asset digests loaded from mounted cartridge YAML-LD.
pub(crate) fn set_community_grounds_digests(pins: BTreeMap<String, String>) {
    COMMUNITY_GROUNDS_PIN_MAP.with(|m| {
        *m.borrow_mut() = pins
            .into_iter()
            .map(|(k, v)| (k, v.trim().to_ascii_lowercase()))
            .collect();
    });
}

/// Resolves a verified non-zero `VerifiedSha256` digest for a community-grounds asset URL (fail-closed).
pub(super) fn verified_community_grounds_digest(url: &str) -> Result<VerifiedSha256, VerifiedDigestError> {
    if let Some(hex) = COMMUNITY_GROUNDS_PIN_MAP.with(|m| m.borrow().get(url).cloned()) {
        return VerifiedSha256::from_hex(&hex);
    }
    if let Some(d) = crate::runtime::federation::resolve_in_repo_manifest_digest("", url) {
        return Ok(d);
    }
    Err(VerifiedDigestError::Empty)
}

pub(super) struct EraVehicleSpec {
    pub(super) canonical_id: &'static str,
    pub(super) asset_id: Option<&'static str>,
    pub(super) asset_url: Option<&'static str>,
    pub(super) toast_label: &'static str,
    pub(super) kerb_mass_kg: f64,
    pub(super) top_speed_kmh: f64,
    pub(super) accel_mps2: f64,
    pub(super) brake_mps2: f64,
    pub(super) max_steer_deg: f64,
    pub(super) length_m: f64,
    pub(super) wheelbase_m: f64,
    pub(super) drivetrain: super::super::vehicle::Drivetrain,
}

impl EraVehicleSpec {
    pub(super) fn to_descriptor(&self) -> VehicleDescriptor {
        let mut desc = VehicleDescriptor::default_passat_b7_jayco();
        desc.id = self.canonical_id.to_string();
        desc.title = self.toast_label.to_string();
        if let Some(url) = self.asset_url {
            if let Some(digest) = self
                .asset_id
                .and_then(|id| crate::runtime::federation::resolve_in_repo_manifest_digest(id, url))
                .and_then(|d| webizen_kinematics::vehicle::VerifiedSha256::parse(&d.to_hex()).ok())
            {
                desc.tow_vehicle.asset_10d_url = Some(url.to_string());
                desc.tow_vehicle.asset_sha256 = Some(digest);
            }
        }
        desc.tow_vehicle.kerb_mass_kg = self.kerb_mass_kg;
        desc.tow_vehicle.top_speed_kmh = self.top_speed_kmh;
        desc.tow_vehicle.accel_mps2 = self.accel_mps2;
        desc.tow_vehicle.brake_mps2 = self.brake_mps2;
        desc.tow_vehicle.max_steer_deg = self.max_steer_deg;
        desc.tow_vehicle.length_m = self.length_m;
        desc.tow_vehicle.wheelbase_m = self.wheelbase_m;
        desc.tow_vehicle.drivetrain = self.drivetrain;
        desc
    }
}

pub(super) fn resolve_era_vehicle_spec(raw: &str) -> Option<EraVehicleSpec> {
    use super::super::vehicle::Drivetrain;
    match raw.trim().to_ascii_lowercase().as_str() {
        "compact-cabriolet-1998-red" | "peugeot-306-cabriolet" | "peugeot" => Some(EraVehicleSpec {
            canonical_id: "compact-cabriolet-1998-red",
            asset_id: Some("era-vehicle-compact-cabriolet-1998-red"),
            asset_url: Some(
                "/poiesis/compact-cabriolet-1998-red/dist/compact-cabriolet-1998-red-pbr.10d",
            ),
            toast_label: "1998 Compact Cabriolet (FWD)",
            kerb_mass_kg: 1215.0,
            top_speed_kmh: 138.0,
            accel_mps2: 3.9,
            brake_mps2: 9.2,
            max_steer_deg: 36.0,
            length_m: 4.18,
            wheelbase_m: 2.58,
            drivetrain: Drivetrain::Fwd,
        }),
        "awd-estate-wagon-1996-white" | "subaru-liberty-1996" | "subaru" => {
            Some(EraVehicleSpec {
                canonical_id: "awd-estate-wagon-1996-white",
                asset_id: Some("era-vehicle-awd-estate-wagon-1996-white"),
                asset_url: Some(
                    "/poiesis/awd-estate-wagon-1996-white/dist/awd-estate-wagon-1996-white-pbr.10d",
                ),
                toast_label: "1996 AWD Estate Wagon (AWD)",
                kerb_mass_kg: 1365.0,
                top_speed_kmh: 132.0,
                accel_mps2: 3.6,
                brake_mps2: 8.8,
                max_steer_deg: 34.0,
                length_m: 4.67,
                wheelbase_m: 2.63,
                drivetrain: Drivetrain::Awd,
            })
        }
        "crosscountry-estate-wagon-2006-grey" | "volvo-xc70-2006" | "volvo" => Some(EraVehicleSpec {
            canonical_id: "crosscountry-estate-wagon-2006-grey",
            asset_id: Some("era-vehicle-crosscountry-estate-wagon-2006-grey"),
            asset_url: Some(
                "/poiesis/crosscountry-estate-wagon-2006-grey/dist/crosscountry-estate-wagon-2006-grey-pbr.10d",
            ),
            toast_label: "2006 Cross-Country Estate Wagon (AWD)",
            kerb_mass_kg: 1715.0,
            top_speed_kmh: 130.0,
            accel_mps2: 3.2,
            brake_mps2: 8.4,
            max_steer_deg: 31.5,
            length_m: 4.73,
            wheelbase_m: 2.76,
            drivetrain: Drivetrain::Awd,
        }),
        "touring-estate-wagon-2009-silver" | "audi-a4-avant-2009" | "audi" => Some(EraVehicleSpec {
            canonical_id: "touring-estate-wagon-2009-silver",
            asset_id: Some("era-vehicle-touring-estate-wagon-2009-silver"),
            asset_url: Some(
                "/poiesis/touring-estate-wagon-2009-silver/dist/touring-estate-wagon-2009-silver-pbr.10d",
            ),
            toast_label: "2009 Touring Estate Wagon (AWD)",
            kerb_mass_kg: 1580.0,
            top_speed_kmh: 140.0,
            accel_mps2: 4.2,
            brake_mps2: 9.5,
            max_steer_deg: 33.0,
            length_m: 4.70,
            wheelbase_m: 2.81,
            drivetrain: Drivetrain::Awd,
        }),
        "touring-camper-van" | "van" | "touring-campervan" => {
            Some(EraVehicleSpec {
                canonical_id: "touring-camper-van",
                asset_id: Some("era-vehicle-touring-camper-van"),
                asset_url: Some(
                    "/poiesis/touring-campervan/dist/touring-campervan-pbr.10d",
                ),
                toast_label: "Touring Camper Van (RWD)",
                kerb_mass_kg: 2180.0,
                top_speed_kmh: 118.0,
                accel_mps2: 2.5,
                brake_mps2: 7.6,
                max_steer_deg: 30.0,
                length_m: 4.90,
                wheelbase_m: 3.00,
                drivetrain: Drivetrain::Rwd,
            })
        }
        "passat-b7-jayco" | "passat-b7" | "car-passat-b7" | "passat" | "default" => {
            Some(EraVehicleSpec {
                canonical_id: "passat-b7-jayco",
                asset_id: None,
                asset_url: None,
                toast_label: "Station Wagon Field Car (FWD)",
                kerb_mass_kg: 1620.0,
                top_speed_kmh: 135.0,
                accel_mps2: 3.4,
                brake_mps2: 8.5,
                max_steer_deg: 32.0,
                length_m: 4.77,
                wheelbase_m: 2.71,
                drivetrain: Drivetrain::Fwd,
            })
        }
        _ => None,
    }
}

pub(super) fn resolve_place_coords(raw: &str) -> Option<(f64, f64, f64, &'static str)> {
    match raw.trim().trim_start_matches('#').to_ascii_lowercase().as_str() {
        "cotter-field-studio" | "field-studio" | "campsite" | "campsite-clearing" | "forest"
        | "forestcampsite" | "forest-campsite" => Some((
            CAMPSITE_SPAWN_X,
            CAMPSITE_SPAWN_Z,
            CAMPSITE_SPAWN_YAW_RAD,
            "Field Studio",
        )),
        "road" | "corridor" | "roadcorridor" | "road-corridor" | "riparian-creek"
        | "creek-crossing" => Some((16.8, 18.3, 0.45, "Riparian Creek Crossing")),
        "community" | "community-grounds" | "town" | "townoutskirtscommunitygrounds" | "cotter"
        | "cotter-bend" | "cotter-bend-picnic" | "cotter-campground"
        | "cotter-bend-campground" => Some((52.0, 148.0, -0.85, "Cotter & Community Grounds")),
        "star-taxi-pad" | "field-studio/star-taxi-pad" => {
            Some((-18.0, 28.6, std::f64::consts::PI, "Star Taxi Pad"))
        }
        _ => None,
    }
}

pub(super) fn is_community_grounds_place(slug: &str) -> bool {
    matches!(
        slug.trim().trim_start_matches('#').to_ascii_lowercase().as_str(),
        "community"
            | "community-grounds"
            | "town"
            | "townoutskirtscommunitygrounds"
            | "cotter"
            | "cotter-bend"
            | "cotter-bend-picnic"
            | "cotter-campground"
            | "cotter-bend-campground"
    )
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn request_community_grounds_stream(_state: &Shared, _cx: f64, _cz: f64) {}

#[cfg(target_arch = "wasm32")]
pub(super) fn request_community_grounds_stream(state: &Shared, cx: f64, cz: f64) {
    let already_streamed = PLAY_BRIDGE.with(|b| {
        let mut br = b.borrow_mut();
        if br.community_grounds_streamed {
            true
        } else {
            br.community_grounds_streamed = true;
            false
        }
    });
    if already_streamed {
        return;
    }

    let s = state.clone();
    let dw = PLAY_BRIDGE.with(|b| b.borrow().dynamic_world.clone());
    wasm_bindgen_futures::spawn_local(async move {
        for _ in 0..24 {
            let has_terrain = s
                .try_borrow()
                .map(|w| super::super::stream::upload_has_catchment_terrain(&w.upload))
                .unwrap_or(false);
            if has_terrain {
                break;
            }
            super::super::stream::sleep_ms(250).await;
        }

        let region = PLAY_BRIDGE.with(|b| b.borrow().drive_region.clone());
        let mk_placement = |id: String, dx: f64, dz: f64, yaw: f64, sc: f64| {
            let px = cx + dx;
            let pz = cz + dz;
            let py = live_ground_at(px, pz, region.as_deref());
            super::super::instances::Placement {
                id,
                translation: [px, py, pz],
                rotation: quat_yaw_pitch_roll(yaw, 0.0, 0.0),
                scale: [sc, sc, sc],
            }
        };
        let mk_sloped_placement = |id: String, dx: f64, dz: f64, yaw: f64, sc: f64, r: f64, sink: f64| {
            let px = cx + dx;
            let pz = cz + dz;
            let mut min_g = live_ground_at(px, pz, region.as_deref());
            for (ox, oz) in [(r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)] {
                let h = live_ground_at(px + ox, pz + oz, region.as_deref());
                if h.is_finite() { min_g = min_g.min(h); }
            }
            super::super::instances::Placement {
                id,
                translation: [px, min_g - sink, pz],
                rotation: quat_yaw_pitch_roll(yaw, 0.0, 0.0),
                scale: [sc, sc, sc],
            }
        };
        let mk_verified_asset = |id: &str, url: &str, placements: Vec<super::super::instances::Placement>| -> Option<Asset> {
            let digest = verified_community_grounds_digest(url).ok()?;
            Some(Asset {
                id: id.into(),
                url: url.into(),
                colour: [1.0, 1.0, 1.0, 1.0],
                sha256: digest.to_hex(),
                placements,
            })
        };

        let candidates = [
            mk_verified_asset(
                "cotter-cg-bbq-shelter",
                "/poiesis/cotter-camp-bbq-shelter/dist/cotter-camp-bbq-shelter-pbr.10d",
                vec![
                    mk_sloped_placement("cotter-cg-bbq-shelter-west".into(), -6.5, -4.0, 0.35, 1.0, 1.05, 0.04),
                    mk_sloped_placement("cotter-cg-bbq-shelter-east".into(), 7.5, -7.5, -0.55, 1.0, 1.05, 0.04),
                ],
            ),
            mk_verified_asset(
                "cotter-cg-dome-tent",
                "/poiesis/cotter-dome-field-tent/dist/cotter-dome-field-tent-pbr.10d",
                vec![mk_sloped_placement(
                    "cotter-cg-dome-tent-main".into(),
                    -2.2,
                    -6.2,
                    0.65,
                    1.0,
                    1.05,
                    0.04,
                )],
            )
            .map(|mut a| {
                a.colour = [0.44, 0.48, 0.36, 1.0];
                a
            }),
            mk_verified_asset(
                "cotter-cg-river-steps",
                "/poiesis/cotter-road-corridor/dist/variants/cotter-river-access-steps-43936e0e3983.10d",
                vec![mk_placement(
                    "cotter-cg-river-steps-main".into(),
                    4.0,
                    6.5,
                    2.35,
                    1.0,
                )],
            ),
            mk_verified_asset(
                "cotter-cg-granite-boulder",
                "/intenteco/cotter-river-riparian-substrate/dist/variants/cotter-dark-granite-boulder-84e4eaca87ae.10d",
                vec![
                    mk_sloped_placement("cotter-cg-boulder-01".into(), -11.0, -1.5, 0.4, 1.05, 0.35, 0.25),
                    mk_sloped_placement("cotter-cg-boulder-02".into(), -8.5, -10.5, 1.7, 0.92, 0.35, 0.22),
                    mk_sloped_placement("cotter-cg-boulder-03".into(), 1.5, -12.0, 2.8, 1.12, 0.35, 0.27),
                    mk_sloped_placement("cotter-cg-boulder-04".into(), 11.5, -4.0, 4.1, 0.96, 0.35, 0.23),
                    mk_sloped_placement("cotter-cg-boulder-05".into(), 10.0, 4.5, 5.2, 1.08, 0.35, 0.26),
                    mk_sloped_placement("cotter-cg-boulder-06".into(), -9.5, 7.0, 0.9, 0.88, 0.35, 0.21),
                ],
            )
            .map(|mut a| {
                a.colour = [0.24, 0.23, 0.22, 1.0];
                a
            }),
            mk_verified_asset(
                "cotter-cg-she-oak",
                "/intenteco/casuarina-cunninghamiana/dist/casuarina-cunninghamiana-pbr.10d",
                vec![
                    mk_placement("cotter-cg-she-oak-01".into(), 10.5, 9.5, 0.25, 1.0),
                    mk_placement("cotter-cg-she-oak-02".into(), 1.5, 12.5, 1.9, 1.1),
                    mk_placement("cotter-cg-she-oak-03".into(), -7.5, 11.0, 3.4, 0.95),
                    mk_placement("cotter-cg-she-oak-04".into(), 14.0, 2.0, 4.8, 1.05),
                ],
            ),
            mk_verified_asset(
                "cotter-cg-pacific-black-duck",
                "/intenteco/anas-superciliosa/dist/anas-superciliosa-pbr.10d",
                vec![
                    mk_placement("cotter-cg-duck-01".into(), 5.8, 10.2, 0.8, 1.0),
                    mk_placement("cotter-cg-duck-02".into(), 7.2, 11.4, -1.2, 0.95),
                    mk_placement("cotter-cg-duck-03".into(), 3.4, 11.0, 2.1, 1.0),
                ],
            ),
        ];

        for asset in candidates.into_iter().flatten() {
            let _ = super::super::dynamic_world::fetch_and_mount_dynamic_mesh(
                "community-grounds",
                asset,
                0,
                &s,
                &dw,
            )
            .await;
            super::super::stream::sleep_ms(8).await;
        }
        if let Ok(mut w) = s.try_borrow_mut() {
            flush_resident_instances(&mut w);
            publish_ewm_state(&mut w);
        }
    });
}

/// Compute a safe viewing/landing point ~3.5 m back along the approach vector from a visited
/// species or camp object, clamped outside camp obstacles and raised above water level + 0.35 m.
pub(super) fn compute_safe_visit_landing<G, C>(
    target_x: f64,
    target_z: f64,
    from_x: f64,
    from_z: f64,
    ground_at: G,
    clamp_obstacles: C,
) -> (f64, f64, f64, f64)
where
    G: Fn(f64, f64) -> f64,
    C: Fn(f64, f64, f64) -> (f64, f64),
{
    const VISIT_OFFSET_M: f64 = 3.5;
    const OBSTACLE_CLEARANCE_M: f64 = 0.55;
    let min_dry_y = super::super::vehicle::CATCHMENT_WATER_LEVEL_M + 0.35;

    let dx = from_x - target_x;
    let dz = from_z - target_z;
    let dist = dx.hypot(dz);
    let (nx, nz) = if dist > 0.25 {
        (dx / dist, dz / dist)
    } else {
        (0.0, 1.0)
    };

    let (mut best_x, mut best_z) = clamp_obstacles(
        target_x + nx * VISIT_OFFSET_M,
        target_z + nz * VISIT_OFFSET_M,
        OBSTACLE_CLEARANCE_M,
    );
    let mut best_ground = ground_at(best_x, best_z);

    if best_ground < min_dry_y {
        let bearings: [(f64, f64); 8] = [
            (0.0, 1.0),
            (1.0, 0.0),
            (0.0, -1.0),
            (-1.0, 0.0),
            (0.7071, 0.7071),
            (-0.7071, 0.7071),
            (0.7071, -0.7071),
            (-0.7071, -0.7071),
        ];
        for (bx, bz) in bearings {
            let (cx, cz) = clamp_obstacles(
                target_x + bx * VISIT_OFFSET_M,
                target_z + bz * VISIT_OFFSET_M,
                OBSTACLE_CLEARANCE_M,
            );
            let gy = ground_at(cx, cz);
            if gy > best_ground {
                best_x = cx;
                best_z = cz;
                best_ground = gy;
            }
        }
    }

    let safe_y = best_ground.max(min_dry_y);
    let facing_yaw = (best_x - target_x).atan2(best_z - target_z);
    (best_x, safe_y, best_z, facing_yaw)
}
