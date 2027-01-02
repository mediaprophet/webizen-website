// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//!
//! Declarative multi-rig descriptor schema (`webizen.vehicle-descriptor/v1`).

use super::constants::{
    JAYCO_DRAWBAR_LEN_M, JAYCO_MASS_KG, JAYCO_MAX_JACKKNIFE_DEG, PASSAT_HITCH_OFFSET_Z_M,
    PASSAT_KERB_MASS_KG, PASSAT_MAX_STEER_RAD, PASSAT_WHEELBASE_M, PASSAT_WHEEL_RADIUS_M,
    VEHICLE_DESCRIPTOR_SCHEMA,
};
use super::surface::SurfaceType;
use super::verified_digest::VerifiedSha256;
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

fn default_auto_recenter_s() -> f64 {
    2.2
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RigClass {
    SoloCar,
    CarCamperTrailer,
    Campervan,
    #[serde(rename = "4wd-caravan")]
    FourWdCaravan,
    #[serde(rename = "4wd-rooftop-tent")]
    FourWdRooftopTent,
}

impl RigClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            RigClass::SoloCar => "solo-car",
            RigClass::CarCamperTrailer => "car-camper-trailer",
            RigClass::Campervan => "campervan",
            RigClass::FourWdCaravan => "4wd-caravan",
            RigClass::FourWdRooftopTent => "4wd-rooftop-tent",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Drivetrain {
    Fwd,
    Rwd,
    Awd,
    #[serde(rename = "4wd")]
    FourWd,
}

impl Drivetrain {
    /// Modest off-bitumen traction multiplier for AWD/4WD rigs (strictly capped by physics).
    pub const fn loose_surface_grip_scale(self, surface: SurfaceType) -> f64 {
        match (self, surface) {
            (Drivetrain::FourWd, SurfaceType::GravelTrack) => 1.12,
            (Drivetrain::FourWd, SurfaceType::GrassClearing) => 1.15,
            (Drivetrain::FourWd, SurfaceType::AlluvialSilt) => 1.22,
            (Drivetrain::FourWd, SurfaceType::CreekBank) => 1.25,
            (Drivetrain::Awd, SurfaceType::GravelTrack) => 1.08,
            (Drivetrain::Awd, SurfaceType::GrassClearing) => 1.10,
            (Drivetrain::Awd, SurfaceType::AlluvialSilt) => 1.12,
            (Drivetrain::Awd, SurfaceType::CreekBank) => 1.14,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrailerKind {
    CamperTrailer,
    CaravanSingleAxle,
    CaravanTandem,
    UtilityTrailer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeployFeature {
    PopTop,
    Awning,
    StabiliserLegs,
    PortableSolar,
    StarlinkDish,
    Annex,
    RooftopTent,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TowVehicleSpec {
    #[serde(default)]
    pub asset_10d_url: Option<String>,
    #[serde(default)]
    pub asset_sha256: Option<VerifiedSha256>,
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub wheelbase_m: f64,
    pub wheel_radius_m: f64,
    pub kerb_mass_kg: f64,
    pub gvm_kg: f64,
    pub gcm_kg: f64,
    pub max_braked_tow_kg: f64,
    pub max_towball_kg: f64,
    pub top_speed_kmh: f64,
    pub accel_mps2: f64,
    pub brake_mps2: f64,
    pub max_steer_deg: f64,
    pub drivetrain: Drivetrain,
    #[serde(default)]
    pub hitch_offset_z_m: Option<f64>,
}

impl TowVehicleSpec {
    pub fn effective_hitch_offset_z_m(&self) -> f64 {
        self.hitch_offset_z_m
            .unwrap_or_else(|| -(self.length_m * 0.49))
    }

    pub fn effective_track_width_m(&self) -> f64 {
        (self.width_m - 0.268).clamp(1.30, 2.25)
    }

    pub fn effective_max_steer_rad(&self) -> f64 {
        self.max_steer_deg.to_radians().clamp(0.30, 0.80)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrailerSpec {
    pub id: String,
    pub title: String,
    pub kind: TrailerKind,
    #[serde(default)]
    pub asset_10d_url: Option<String>,
    #[serde(default)]
    pub asset_sha256: Option<VerifiedSha256>,
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub axle_offset_m: f64,
    pub atm_kg: f64,
    pub towball_kg: f64,
    pub max_articulation_deg: f64,
    pub occludes_rear_mirror: bool,
    #[serde(default = "default_true")]
    pub hitchable_default: bool,
}

impl TrailerSpec {
    pub fn effective_track_width_m(&self) -> f64 {
        (self.width_m - 0.23).clamp(1.20, 2.35)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraSpec {
    pub chase_distance_m: f64,
    pub chase_height_m: f64,
    pub wide_tow_distance_m: f64,
    pub wide_tow_height_m: f64,
    pub fov_min_deg: f64,
    pub fov_max_deg: f64,
    #[serde(default = "default_auto_recenter_s")]
    pub auto_recenter_s: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThermalSpec {
    pub normal_coolant_c: f64,
    pub warn_coolant_c: f64,
    pub normal_oil_c: f64,
    pub warn_oil_c: f64,
    pub grade_load_factor: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LivingFitoutSpec {
    pub berths: u8,
    pub supports_camp_deploy: bool,
    #[serde(default)]
    pub deploy_features: Vec<DeployFeature>,
    pub solar_watts: f64,
    pub battery_kwh: f64,
    pub water_litres: f64,
    pub self_contained: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EconomicsAudSpec {
    pub purchase_estimate_aud: f64,
    pub fitout_estimate_aud: f64,
    pub weekly_fuel_maint_aud: f64,
    #[serde(default)]
    pub fuel_l_per_100km_solo: Option<f64>,
    #[serde(default)]
    pub fuel_l_per_100km_towing: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VehicleDescriptor {
    #[serde(rename = "@context", default, skip_serializing_if = "Option::is_none")]
    pub context: Option<serde_json::Value>,
    #[serde(rename = "@id", default, skip_serializing_if = "Option::is_none")]
    pub iri: Option<String>,
    #[serde(rename = "@type", default, skip_serializing_if = "Option::is_none")]
    pub rdf_type: Option<serde_json::Value>,
    pub schema: String,
    pub id: String,
    pub title: String,
    pub rig_class: RigClass,
    #[serde(default)]
    pub description: Option<String>,
    pub tow_vehicle: TowVehicleSpec,
    #[serde(default)]
    pub trailer: Option<TrailerSpec>,
    pub camera: CameraSpec,
    pub thermal: ThermalSpec,
    pub living_fitout: LivingFitoutSpec,
    pub economics_aud: EconomicsAudSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub odrl_policy: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maturity_tier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<serde_json::Value>,
    #[serde(default, flatten)]
    pub extensions: std::collections::BTreeMap<String, serde_json::Value>,
}

const fn multipart_catalog_digest() -> Option<VerifiedSha256> {
    Option::None
}

impl VehicleDescriptor {
    /// Parse and validate a semantic `yaml-ld-q42` vehicle descriptor value per `WCTS-0013`.
    pub fn from_semantic_value(val: serde_json::Value) -> Result<Self, String> {
        let desc: Self = serde_json::from_value(val)
            .map_err(|e| format!("Invalid semantic vehicle descriptor: {e}"))?;
        let ctx_text = desc
            .context
            .as_ref()
            .and_then(|c| serde_json::to_string(c).ok())
            .unwrap_or_default();
        if ctx_text.is_empty()
            || (!ctx_text.contains("https://ns.civics.au/")
                && !ctx_text.contains("https://ns.webcivics.net/")
                && !ctx_text.contains("https://qualiadb.org/"))
        {
            return Err("Vehicle descriptor missing canonical @context namespace (https://ns.civics.au/*)".into());
        }
        if desc.iri.as_deref().is_none_or(|s| s.trim().is_empty()) {
            return Err("Vehicle descriptor missing required non-empty @id".into());
        }
        let type_ok = match &desc.rdf_type {
            Some(serde_json::Value::String(s)) => !s.trim().is_empty(),
            Some(serde_json::Value::Array(a)) => !a.is_empty() && a.iter().all(|v| v.as_str().is_some_and(|s| !s.trim().is_empty())),
            _ => false,
        };
        if !type_ok {
            return Err("Vehicle descriptor missing required non-empty @type".into());
        }
        desc.validate()?;
        Ok(desc)
    }

    /// Parse and validate a `webizen.vehicle-descriptor/v1` JSON document.
    pub fn parse_json(raw: &str) -> Result<Self, String> {
        let desc: Self =
            serde_json::from_str(raw).map_err(|e| format!("Invalid vehicle descriptor JSON: {e}"))?;
        desc.validate()?;
        Ok(desc)
    }

    /// Structural and physical sanity checks mirroring `vehicle-descriptor.schema.json`.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != VEHICLE_DESCRIPTOR_SCHEMA {
            return Err(format!(
                "Unsupported vehicle descriptor schema '{}', expected '{}'",
                self.schema, VEHICLE_DESCRIPTOR_SCHEMA
            ));
        }
        if self.id.len() < 2 || self.id.len() > 49 {
            return Err(format!("Invalid vehicle id length: '{}'", self.id));
        }
        if !self
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            || self.id.starts_with('-')
        {
            return Err(format!("Invalid vehicle id characters: '{}'", self.id));
        }
        if self.title.trim().is_empty() {
            return Err("Vehicle title must not be empty".into());
        }
        if !(2.5..=10.0).contains(&self.tow_vehicle.length_m)
            || !(1.8..=6.0).contains(&self.tow_vehicle.wheelbase_m)
            || !(700.0..=5500.0).contains(&self.tow_vehicle.kerb_mass_kg)
            || !(40.0..=140.0).contains(&self.tow_vehicle.top_speed_kmh)
            || !(0.8..=6.0).contains(&self.tow_vehicle.accel_mps2)
            || !(2.5..=14.0).contains(&self.tow_vehicle.brake_mps2)
        {
            return Err(format!("Tow vehicle physical parameters out of bounds for '{}'", self.id));
        }
        if self.camera.fov_max_deg < self.camera.fov_min_deg {
            return Err("camera.fov_max_deg must be >= camera.fov_min_deg".into());
        }
        if self.camera.wide_tow_distance_m < self.camera.chase_distance_m {
            return Err("camera.wide_tow_distance_m must be >= camera.chase_distance_m".into());
        }
        if self.thermal.warn_coolant_c <= self.thermal.normal_coolant_c
            || self.thermal.warn_oil_c <= self.thermal.normal_oil_c
        {
            return Err("thermal warning thresholds must exceed normal operating temps".into());
        }
        if self.tow_vehicle.asset_10d_url.is_some() && self.tow_vehicle.asset_sha256.is_none() {
            return Err(format!(
                "Tow vehicle '{}' specifies asset_10d_url without verified asset_sha256",
                self.id
            ));
        }
        if let Some(tr) = &self.trailer {
            if tr.asset_10d_url.is_some() && tr.asset_sha256.is_none() {
                return Err(format!(
                    "Trailer '{}' specifies asset_10d_url without verified asset_sha256",
                    tr.id
                ));
            }
            if !(1.2..=6.5).contains(&tr.axle_offset_m)
                || !(350.0..=3800.0).contains(&tr.atm_kg)
                || !(45.0..=82.0).contains(&tr.max_articulation_deg)
            {
                return Err(format!("Trailer physical parameters out of bounds for '{}'", tr.id));
            }
        }
        Ok(())
    }

    /// Built-in default descriptor for the gold touring wagon + 1980s vintage fold-out camper-trailer.
    pub fn default_passat_b7_jayco() -> Self {
        Self {
            context: Some(serde_json::json!({
                "@vocab": "https://ns.civics.au/qualiadb/core#",
                "qdb": "https://ns.civics.au/qualiadb/core#",
                "qfmt": "https://ns.civics.au/qualiadb/formats#",
                "poiesis": "https://ns.civics.au/qualia-poiesis/biosphere-techne#",
                "webizen": "https://ns.civics.au/webizen/fiduciary#",
                "hro": "https://ns.civics.au/human-rights-odrl#",
                "dcat": "http://www.w3.org/ns/dcat#",
                "qudt": "http://qudt.org/schema/qudt/",
                "xsd": "http://www.w3.org/2001/XMLSchema#"
            })),
            iri: Some("urn:qualia:vehicle:passat-b7-jayco".into()),
            rdf_type: Some(serde_json::json!([
                "HypermediaAssetManifest",
                "EngineeredTwin",
                "dcat:Dataset",
                "poiesis:RigDescriptor"
            ])),
            schema: VEHICLE_DESCRIPTOR_SCHEMA.to_string(),
            id: "passat-b7-jayco".to_string(),
            title: "Gold Touring Wagon + 1980s Vintage Fold-Out Camper-Trailer".to_string(),
            rig_class: RigClass::CarCamperTrailer,
            description: Some(
                "Gold Touring Wagon paired with an articulated 1980s Vintage Fold-Out wind-up camper-trailer."
                    .to_string(),
            ),
            tow_vehicle: TowVehicleSpec {
                // Multi-part asset assembled from catalog; no single .10d URL/digest applies.
                asset_10d_url: Option::None,
                asset_sha256: multipart_catalog_digest(),
                length_m: 4.77,
                width_m: 1.82,
                height_m: 1.52,
                wheelbase_m: PASSAT_WHEELBASE_M,
                wheel_radius_m: PASSAT_WHEEL_RADIUS_M,
                kerb_mass_kg: PASSAT_KERB_MASS_KG,
                gvm_kg: 2150.0,
                gcm_kg: 3950.0,
                max_braked_tow_kg: 1800.0,
                max_towball_kg: 90.0,
                top_speed_kmh: 135.0,
                accel_mps2: 3.4,
                brake_mps2: 8.5,
                max_steer_deg: PASSAT_MAX_STEER_RAD.to_degrees(),
                drivetrain: Drivetrain::Fwd,
                hitch_offset_z_m: Some(PASSAT_HITCH_OFFSET_Z_M),
            },
            trailer: Some(TrailerSpec {
                id: "jayco-swan-1986".to_string(),
                title: "1980s Vintage Fold-Out Wind-Up Camper".to_string(),
                kind: TrailerKind::CamperTrailer,
                // Standalone abstract default descriptor; concrete URL requires VerifiedSha256.
                asset_10d_url: Option::None,
                asset_sha256: multipart_catalog_digest(),
                length_m: 4.35,
                width_m: 2.08,
                height_m: 1.62,
                axle_offset_m: JAYCO_DRAWBAR_LEN_M,
                atm_kg: JAYCO_MASS_KG,
                towball_kg: 82.0,
                max_articulation_deg: JAYCO_MAX_JACKKNIFE_DEG,
                occludes_rear_mirror: false,
                hitchable_default: true,
            }),
            camera: CameraSpec {
                chase_distance_m: 7.8,
                chase_height_m: 2.6,
                wide_tow_distance_m: 13.8,
                wide_tow_height_m: 4.2,
                fov_min_deg: 54.0,
                fov_max_deg: 67.0,
                auto_recenter_s: 2.2,
            },
            thermal: ThermalSpec {
                normal_coolant_c: 89.0,
                warn_coolant_c: 104.0,
                normal_oil_c: 94.0,
                warn_oil_c: 126.0,
                grade_load_factor: 1.05,
            },
            living_fitout: LivingFitoutSpec {
                berths: 4,
                supports_camp_deploy: true,
                deploy_features: vec![
                    DeployFeature::PopTop,
                    DeployFeature::Awning,
                    DeployFeature::StabiliserLegs,
                    DeployFeature::PortableSolar,
                    DeployFeature::StarlinkDish,
                    DeployFeature::Annex,
                ],
                solar_watts: 360.0,
                battery_kwh: 2.56,
                water_litres: 82.0,
                self_contained: false,
            },
            economics_aud: EconomicsAudSpec {
                purchase_estimate_aud: 19500.0,
                fitout_estimate_aud: 4200.0,
                weekly_fuel_maint_aud: 185.0,
                fuel_l_per_100km_solo: Some(6.2),
                fuel_l_per_100km_towing: Some(9.8),
            },
            odrl_policy: None,
            maturity_tier: None,
            provenance: None,
            extensions: std::collections::BTreeMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_forward_compatible_descriptor_with_extra_fields() {
        let mut val = serde_json::to_value(VehicleDescriptor::default_passat_b7_jayco())
            .expect("serialize default descriptor");
        val["future_metadata"] = serde_json::json!({ "revision": 2, "note": "additive" });
        val["tow_vehicle"]["future_suspension_hint"] = serde_json::json!("air-spring");
        val["trailer"]["future_awning_span_m"] = serde_json::json!(3.2);
        val["camera"]["future_preset"] = serde_json::json!("campfire");
        val["thermal"]["future_ambient_c"] = serde_json::json!(22.0);
        val["living_fitout"]["future_inverter_w"] = serde_json::json!(2000.0);
        val["economics_aud"]["future_rego_aud"] = serde_json::json!(850.0);

        let desc = VehicleDescriptor::from_semantic_value(val)
            .expect("unknown additive fields must deserialize cleanly");
        assert_eq!(
            desc.extensions.get("future_metadata"),
            Some(&serde_json::json!({ "revision": 2, "note": "additive" }))
        );
    }
}
