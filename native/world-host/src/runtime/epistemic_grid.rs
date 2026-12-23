//! OCS Epistemic 10D Grid, Parent Socket Mount & Ecological Proximity Placement Engine.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Architectural invariant:
//! - Reality (surveyed terrain, LiDAR/DEM, empirical camp/infrastructure) forms the immutable
//!   `Empirical` base-coat anchored to real WGS84 coordinates (`OcsGridAnchor`).
//! - Bitemporal ecological estimates (`ModelEstimate`), community proposals (`Hypothesis`),
//!   structured civics.au branches (`Counterfactual`), and creative realms (`Fictional`)
//!   layer non-destructively over the exact same OCS coordinates.
//! - Zero external JS dependencies: compiles cleanly on both `wasm32-unknown-unknown` and
//!   native `cargo test --lib`.

#![allow(dead_code)]

use super::plenum_world::{BitemporalEarthClock, PlenumWorld, ScenarioBranch};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// WGS84 semi-major axis in metres.
const WGS84_A_M: f64 = 6_378_137.0;
/// WGS84 flattening (`1 / 298.257223563`).
const WGS84_F: f64 = 1.0 / 298.257_223_563;
/// WGS84 first eccentricity squared (`e^2 = f * (2 - f)`).
const WGS84_E2: f64 = WGS84_F * (2.0 - WGS84_F);

// ─────────────────────────────────────────────────────────────────────────────
// 1. Epistemic Classification (Data-Driven from `.10d` CBLD/EMF Schema 134 & `.q42`)
// ─────────────────────────────────────────────────────────────────────────────

/// Non-destructive epistemic provenance class for any asset placed over OCS coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EpistemicClass {
    /// Observed / surveyed real-world base-coat.
    Empirical,
    /// Ecologically or physically inferred from empirical terrain/climate.
    ModelEstimate,
    /// Proposed community grounds or architectural design.
    Hypothesis,
    /// Structured civics.au what-if scenario branch.
    Counterfactual,
    /// Creative / imaginative realm segregated from objective context.
    Fictional,
}

impl EpistemicClass {
    /// Canonical uppercase badge label for HUD and manifest serialization.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Empirical => "EMPIRICAL",
            Self::ModelEstimate => "MODEL ESTIMATE",
            Self::Hypothesis => "HYPOTHESIS",
            Self::Counterfactual => "COUNTERFACTUAL",
            Self::Fictional => "FICTIONAL",
        }
    }

    /// Human-readable epistemic contract description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Empirical => "Observed / surveyed real-world base-coat",
            Self::ModelEstimate => {
                "Ecologically or physically inferred from empirical terrain/climate"
            }
            Self::Hypothesis => "Proposed community grounds or architectural design",
            Self::Counterfactual => "Structured civics.au what-if scenario branch",
            Self::Fictional => "Creative / imaginative realm segregated from objective context",
        }
    }

    /// True when this layer represents the immutable surveyed reality base-coat.
    pub const fn is_objective_base_coat(self) -> bool {
        matches!(self, Self::Empirical)
    }

    /// True when this layer must remain segregated from objective empirical context.
    pub const fn is_segregated_fiction(self) -> bool {
        matches!(self, Self::Fictional)
    }

    /// All five epistemic classes in canonical layering order (base-coat to fiction).
    pub const fn all() -> [Self; 5] {
        [
            Self::Empirical,
            Self::ModelEstimate,
            Self::Hypothesis,
            Self::Counterfactual,
            Self::Fictional,
        ]
    }

    /// Decode an [`EpistemicClass`] from a `.q42` / `CBLD` / EMF Schema 134 vocabulary token.
    pub fn from_token(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "empirical"
            | "measured-gis"
            | "calibratedmeasurement"
            | "calibrated-measurement" => Some(Self::Empirical),
            "model-estimate"
            | "model estimate"
            | "modelestimate"
            | "vis-only"
            | "biophysical-prospect"
            | "authored-artwork" => Some(Self::ModelEstimate),
            "hypothesis" | "proposal" => Some(Self::Hypothesis),
            "counterfactual" => Some(Self::Counterfactual),
            "fictional" | "fiction" => Some(Self::Fictional),
            _ => None,
        }
    }

    /// Map an EMF Schema 134 binary epistemic band code (`0..=7`) to [`EpistemicClass`].
    pub const fn from_emf_schema_134_code(code: u8) -> Self {
        match code {
            2 | 3 => Self::Empirical,      // CalibratedMeasurement | EMPIRICAL
            0 | 1 | 4 => Self::ModelEstimate, // VIS_ONLY | BIOPHYSICAL_PROSPECT | MODEL_ESTIMATE
            5 => Self::Hypothesis,         // HYPOTHESIS
            6 => Self::Counterfactual,     // COUNTERFACTUAL
            7 => Self::Fictional,          // FICTIONAL
            _ => Self::ModelEstimate,
        }
    }
}

/// Resolve an asset's [`EpistemicClass`] strictly from its `.q42` / `.10d` (`CBLD` or EMF Schema 134)
/// metadata rather than hardcoded Rust vehicle/asset ID prefixes.
///
/// Unrecognized or omitted tokens default conservatively to [`EpistemicClass::ModelEstimate`] so
/// unverified assets are never falsely elevated to [`EpistemicClass::Empirical`].
pub fn resolve_asset_epistemic(
    declared_token: Option<&str>,
    emf_schema_134_code: Option<u8>,
) -> EpistemicClass {
    if let Some(tok) = declared_token {
        if let Some(cls) = EpistemicClass::from_token(tok) {
            return cls;
        }
    }
    if let Some(code) = emf_schema_134_code {
        return EpistemicClass::from_emf_schema_134_code(code);
    }
    EpistemicClass::ModelEstimate
}

/// Per-cell terrain, hydrology & substrate epistemic provenance tier (`WP-23`, `EARTH-05`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpistemicConfidence {
    /// Empirically surveyed modern LiDAR / bathymetric / geodetic DEM cell (e.g. GA ELVIS `1 m`
    /// LiDAR within `2013..=2026.5` on `ScenarioBranch::EmpiricalBaseline`).
    SurveyedLidar,
    /// Pre-survey historical geomorphological, fluvial, or pre-excavation regolith reconstruction
    /// (e.g. `valid_year < 2013.0` such as `1834` pre-road creek-bank or `1984` vintage camp era,
    /// or unsampled analytical fallback cells).
    HistoricalReconstruction,
    /// Forward bitemporal projection or structured civics.au counterfactual branch
    /// (`valid_year > 2026.5` or `scenario_branch != ScenarioBranch::EmpiricalBaseline`).
    ScenarioProjection,
}

impl EpistemicConfidence {
    pub const fn label(self) -> &'static str {
        match self {
            Self::SurveyedLidar => "SURVEYED LIDAR",
            Self::HistoricalReconstruction => "HISTORICAL RECONSTRUCTION",
            Self::ScenarioProjection => "SCENARIO PROJECTION",
        }
    }

    pub const fn to_epistemic_class(self) -> EpistemicClass {
        match self {
            Self::SurveyedLidar => EpistemicClass::Empirical,
            Self::HistoricalReconstruction => EpistemicClass::ModelEstimate,
            Self::ScenarioProjection => EpistemicClass::Counterfactual,
        }
    }

    /// Baseline quantitative confidence score in `[0.0, 1.0]`.
    pub const fn baseline_score_01(self) -> f32 {
        match self {
            Self::SurveyedLidar => 0.98,
            Self::HistoricalReconstruction => 0.74,
            Self::ScenarioProjection => 0.58,
        }
    }
}

/// Per-cell bitemporal epistemic provenance record computed for terrain/clipmap cells.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CellEpistemicProvenance {
    pub confidence: EpistemicConfidence,
    pub epistemic_class: EpistemicClass,
    pub confidence_score_01: f32,
    pub valid_year: f64,
    pub earthwork_weight_01: f32,
    pub has_surveyed_m64: bool,
}

/// Compute per-cell [`EpistemicConfidence`] from the active [`BitemporalEarthClock`],
/// whether a surveyed `Mode 0x02` `.m64` cell covers the coordinate, and Stratum 4 earthwork weight.
#[inline]
pub fn evaluate_cell_epistemic_confidence(
    clock: &BitemporalEarthClock,
    has_surveyed_m64_cell: bool,
    _active_earthwork_weight_01: f64,
) -> EpistemicConfidence {
    if clock.valid_year > 2026.5 || clock.scenario_branch != ScenarioBranch::EmpiricalBaseline {
        EpistemicConfidence::ScenarioProjection
    } else if has_surveyed_m64_cell && clock.valid_year >= 2013.0 {
        EpistemicConfidence::SurveyedLidar
    } else {
        EpistemicConfidence::HistoricalReconstruction
    }
}

/// Evaluate complete per-cell [`CellEpistemicProvenance`] at `(x, z)` against [`PlenumWorld`].
pub fn evaluate_plenum_cell_provenance(
    plenum: &PlenumWorld,
    x: f64,
    z: f64,
) -> CellEpistemicProvenance {
    let has_m64 = plenum.has_m64_coverage_at(x, z);
    let strata = plenum.sample_four_strata(x, z);
    let confidence = evaluate_cell_epistemic_confidence(
        &plenum.clock,
        has_m64,
        strata.earthwork_weight_01,
    );
    let score = match confidence {
        EpistemicConfidence::SurveyedLidar => 0.98_f32,
        EpistemicConfidence::HistoricalReconstruction => {
            // Confidence decays gently further back from modern survey records.
            let years_back = (2013.0 - plenum.clock.valid_year).max(0.0);
            let m64_bonus = if has_m64 { 0.12 } else { 0.0 };
            ((0.76 + m64_bonus) - (years_back / 450.0)).clamp(0.45, 0.89) as f32
        }
        EpistemicConfidence::ScenarioProjection => {
            let years_ahead = (plenum.clock.valid_year - 2026.0).max(0.0);
            (0.68 - (years_ahead / 180.0)).clamp(0.35, 0.68) as f32
        }
    };
    CellEpistemicProvenance {
        confidence,
        epistemic_class: confidence.to_epistemic_class(),
        confidence_score_01: score,
        valid_year: plenum.clock.valid_year,
        earthwork_weight_01: strata.earthwork_weight_01 as f32,
        has_surveyed_m64: has_m64,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 2. OCS WGS84 Grid Anchor & Exclusion Mask
// ─────────────────────────────────────────────────────────────────────────────

/// Anchors real WGS84 geodetic coordinates and a Hilbert spatial index level to
/// Local ENU coordinates (`+X = East`, `+Y = Up`, `+Z = South / -Z = North`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OcsGridAnchor {
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub elev_m: f64,
    pub hilbert_level: u8,
}

impl OcsGridAnchor {
    pub const fn new(lat_deg: f64, lon_deg: f64, elev_m: f64, hilbert_level: u8) -> Self {
        Self {
            lat_deg,
            lon_deg,
            elev_m,
            hilbert_level,
        }
    }

    /// Construct and validate an [`OcsGridAnchor`] decoded from `.q42` / `CBLD` spatial triples.
    pub fn from_graph_record(
        lat_deg: f64,
        lon_deg: f64,
        elev_m: f64,
        hilbert_level: u8,
    ) -> Result<Self, &'static str> {
        if !lat_deg.is_finite() || !(-90.0..=90.0).contains(&lat_deg) {
            return Err("OCS anchor latitude out of [-90, 90] bounds");
        }
        if !lon_deg.is_finite() || !(-180.0..=180.0).contains(&lon_deg) {
            return Err("OCS anchor longitude out of [-180, 180] bounds");
        }
        if !elev_m.is_finite() {
            return Err("OCS anchor elevation must be finite");
        }
        Ok(Self::new(lat_deg, lon_deg, elev_m, hilbert_level.min(30)))
    }

    /// Meridional (`R_M`) and prime-vertical (`R_N`) radii of curvature on WGS84 at `self.lat_deg`.
    #[inline]
    fn radii_of_curvature(&self) -> (f64, f64) {
        let sin_lat = self.lat_deg.to_radians().sin();
        let denom = (1.0 - WGS84_E2 * sin_lat * sin_lat).max(1.0e-12);
        let sqrt_denom = denom.sqrt();
        let r_n = WGS84_A_M / sqrt_denom;
        let r_m = WGS84_A_M * (1.0 - WGS84_E2) / (denom * sqrt_denom);
        (r_m, r_n)
    }

    /// Project a WGS84 `(lat_deg, lon_deg)` point to Local ENU `(x_east_m, z_south_m)`
    /// relative to this anchor (`+X = East`, `+Z = South / -Z = North`).
    pub fn wgs84_to_local_xz(&self, lat_deg: f64, lon_deg: f64) -> [f64; 2] {
        let (r_m, r_n) = self.radii_of_curvature();
        let cos_lat = self.lat_deg.to_radians().cos();
        let d_lat_rad = (lat_deg - self.lat_deg).to_radians();
        let d_lon_rad = (lon_deg - self.lon_deg).to_radians();
        let x_east_m = d_lon_rad * r_n * cos_lat;
        let north_m = d_lat_rad * r_m;
        [x_east_m, -north_m]
    }

    /// Project a WGS84 `(lat_deg, lon_deg, elev_m)` point to Local ENU `[x, y, z]` metres.
    pub fn wgs84_to_local_xyz(&self, lat_deg: f64, lon_deg: f64, elev_m: f64) -> [f64; 3] {
        let [x, z] = self.wgs84_to_local_xz(lat_deg, lon_deg);
        [x, elev_m - self.elev_m, z]
    }

    /// Inverse tangent-plane projection from Local ENU `(x_east_m, z_south_m)` back to WGS84 `(lat_deg, lon_deg)`.
    pub fn local_xz_to_wgs84(&self, x_east_m: f64, z_south_m: f64) -> (f64, f64) {
        let (r_m, r_n) = self.radii_of_curvature();
        let cos_lat = self.lat_deg.to_radians().cos().abs().max(1.0e-9);
        let north_m = -z_south_m;
        let lat_deg = self.lat_deg + (north_m / r_m).to_degrees();
        let lon_deg = self.lon_deg + (x_east_m / (r_n * cos_lat)).to_degrees();
        (lat_deg, lon_deg)
    }

    /// Approximate equatorial cell edge length in metres at `self.hilbert_level`.
    pub fn hilbert_cell_span_m(&self) -> f64 {
        let earth_circ_m = TAU * WGS84_A_M;
        let subdivisions = 2.0_f64.powi(self.hilbert_level.min(30) as i32);
        earth_circ_m / subdivisions
    }
}

/// Geometric footprint registered in an [`ExclusionMask`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ExclusionZone {
    /// Circular exclusion pad (e.g. dome tent, campfire ring, tree trunk clearance).
    Circle {
        cx: f64,
        cz: f64,
        radius_m: f64,
        label: String,
    },
    /// Oriented rectangular exclusion pad (e.g. BBQ concrete slab, vehicle/camper footprint).
    Rect {
        cx: f64,
        cz: f64,
        half_w: f64,
        half_d: f64,
        yaw_rad: f64,
        label: String,
    },
    /// Capsule / road-corridor segment between `(ax, az)` and `(bx, bz)`.
    RoadSegment {
        ax: f64,
        az: f64,
        bx: f64,
        bz: f64,
        half_width_m: f64,
        label: String,
    },
}

impl ExclusionZone {
    /// Returns `true` if `(x, z)` lies inside this footprint (expanded by `clearance_m`).
    pub fn contains(&self, x: f64, z: f64, clearance_m: f64) -> bool {
        let pad = clearance_m.max(0.0);
        match *self {
            Self::Circle {
                cx,
                cz,
                radius_m,
                ..
            } => {
                let r = radius_m.max(0.0) + pad;
                let dx = x - cx;
                let dz = z - cz;
                dx * dx + dz * dz <= r * r
            }
            Self::Rect {
                cx,
                cz,
                half_w,
                half_d,
                yaw_rad,
                ..
            } => {
                let dx = x - cx;
                let dz = z - cz;
                // Inverse Y-yaw transform into the rectangle's local XZ frame.
                let cos_y = yaw_rad.cos();
                let sin_y = yaw_rad.sin();
                let lx = dx * cos_y - dz * sin_y;
                let lz = dx * sin_y + dz * cos_y;
                lx.abs() <= half_w.max(0.0) + pad && lz.abs() <= half_d.max(0.0) + pad
            }
            Self::RoadSegment {
                ax,
                az,
                bx,
                bz,
                half_width_m,
                ..
            } => {
                let r = half_width_m.max(0.0) + pad;
                let abx = bx - ax;
                let abz = bz - az;
                let ab_len_sq = abx * abx + abz * abz;
                let t = if ab_len_sq <= 1.0e-12 {
                    0.0
                } else {
                    (((x - ax) * abx + (z - az) * abz) / ab_len_sq).clamp(0.0, 1.0)
                };
                let proj_x = ax + t * abx;
                let proj_z = az + t * abz;
                let dx = x - proj_x;
                let dz = z - proj_z;
                dx * dx + dz * dz <= r * r
            }
        }
    }
}

/// Spatial exclusion mask storing roads, BBQ concrete slabs, tent pads, and vehicle/camper
/// footprints so procedural ecological placements never spawn inside built/empirical infrastructure.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExclusionMask {
    zones: Vec<ExclusionZone>,
}

/// Alias preserving `ExclusionGrid` naming alongside `ExclusionMask`.
pub type ExclusionGrid = ExclusionMask;

impl ExclusionMask {
    pub fn new() -> Self {
        Self { zones: Vec::new() }
    }

    pub fn add_circle(&mut self, cx: f64, cz: f64, radius_m: f64, label: impl Into<String>) {
        self.zones.push(ExclusionZone::Circle {
            cx,
            cz,
            radius_m: radius_m.max(0.0),
            label: label.into(),
        });
    }

    pub fn add_rect(
        &mut self,
        cx: f64,
        cz: f64,
        half_w: f64,
        half_d: f64,
        yaw_rad: f64,
        label: impl Into<String>,
    ) {
        self.zones.push(ExclusionZone::Rect {
            cx,
            cz,
            half_w: half_w.max(0.0),
            half_d: half_d.max(0.0),
            yaw_rad,
            label: label.into(),
        });
    }

    pub fn add_road_segment(
        &mut self,
        ax: f64,
        az: f64,
        bx: f64,
        bz: f64,
        half_width_m: f64,
        label: impl Into<String>,
    ) {
        self.zones.push(ExclusionZone::RoadSegment {
            ax,
            az,
            bx,
            bz,
            half_width_m: half_width_m.max(0.0),
            label: label.into(),
        });
    }

    /// Returns `true` if `(x, z)` falls inside any registered exclusion footprint.
    pub fn is_excluded(&self, x: f64, z: f64) -> bool {
        self.zones.iter().any(|zone| zone.contains(x, z, 0.0))
    }

    /// Returns `true` if `(x, z)` falls within `clearance_m` of any registered exclusion footprint.
    pub fn is_excluded_with_clearance(&self, x: f64, z: f64, clearance_m: f64) -> bool {
        self.zones
            .iter()
            .any(|zone| zone.contains(x, z, clearance_m))
    }

    pub fn zone_count(&self) -> usize {
        self.zones.len()
    }

    pub fn zones(&self) -> &[ExclusionZone] {
        &self.zones
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 3. Hard Parent-Child Socket Mount Resolver
// ─────────────────────────────────────────────────────────────────────────────

/// Resolved world-space transform and visibility for a socket-mounted child asset.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SocketMountResult {
    pub position: [f64; 3],
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
    pub visible: bool,
}

/// Hard parent-child transform mount (e.g. Starlink Mini mounted flush on the 1980s Jayco
/// vintage camper roof when camp is deployed, stowed cleanly when hitched/packed).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParentSocketMount {
    pub parent_id: String,
    pub child_id: String,
    pub local_offset: [f64; 3],
    pub local_yaw_offset_rad: f64,
    pub require_camp_deployed: bool,
}

impl ParentSocketMount {
    pub fn new(
        parent_id: impl Into<String>,
        child_id: impl Into<String>,
        local_offset: [f64; 3],
        require_camp_deployed: bool,
    ) -> Self {
        Self {
            parent_id: parent_id.into(),
            child_id: child_id.into(),
            local_offset,
            local_yaw_offset_rad: 0.0,
            require_camp_deployed,
        }
    }

    /// Construct a parent-child socket mount directly from `.10d` `AREF`/`INST` or `.q42` socket metadata.
    pub fn from_socket_descriptor(
        parent_id: impl Into<String>,
        child_id: impl Into<String>,
        local_offset: [f64; 3],
        local_yaw_offset_rad: f64,
        require_camp_deployed: bool,
    ) -> Self {
        Self {
            parent_id: parent_id.into(),
            child_id: child_id.into(),
            local_offset,
            local_yaw_offset_rad,
            require_camp_deployed,
        }
    }

    /// Resolve the child's exact world-space position `[cx, cy, cz]` and visibility from the
    /// parent's world pose `(px, py, pz, pyaw, ppitch, proll)` and `camp_deployed` state.
    ///
    /// Applies intrinsic Roll (`Z`) -> Pitch (`X`) -> Yaw (`Y`) in right-handed Y-up ENU;
    /// on level ground (`ppitch == 0.0`, `proll == 0.0`), this reduces identically to pure
    /// Y-axis yaw rotation `[sx * cos(pyaw) + sz * sin(pyaw), sy, -sx * sin(pyaw) + sz * cos(pyaw)]`.
    pub fn resolve(
        &self,
        px: f64,
        py: f64,
        pz: f64,
        pyaw: f64,
        ppitch: f64,
        proll: f64,
        camp_deployed: bool,
    ) -> SocketMountResult {
        let [sx, sy, sz] = self.local_offset;

        // 1. Roll around local Z
        let (sr, cr) = proll.sin_cos();
        let x1 = sx * cr - sy * sr;
        let y1 = sx * sr + sy * cr;
        let z1 = sz;

        // 2. Pitch around local X
        let (sp, cp) = ppitch.sin_cos();
        let x2 = x1;
        let y2 = y1 * cp - z1 * sp;
        let z2 = y1 * sp + z1 * cp;

        // 3. Yaw around world Y
        let (syaw, cyaw) = pyaw.sin_cos();
        let rx = x2 * cyaw + z2 * syaw;
        let ry = y2;
        let rz = -x2 * syaw + z2 * cyaw;

        SocketMountResult {
            position: [px + rx, py + ry, pz + rz],
            yaw_rad: pyaw + self.local_yaw_offset_rad,
            pitch_rad: ppitch,
            roll_rad: proll,
            visible: !self.require_camp_deployed || camp_deployed,
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 4. Slope-Grounded Trunk Elevation
// ─────────────────────────────────────────────────────────────────────────────

/// Compute the grounded Y elevation for a tree trunk of radius `trunk_radius_m` on a terrain
/// slope of `slope_rad` radians so no root flare can ever float on a hillside.
///
/// Formula: `center_y - trunk_radius_m * slope_rad.tan().abs().min(1.5) - min_embed_m`.
#[inline]
pub fn slope_grounded_y(
    center_y: f64,
    trunk_radius_m: f64,
    slope_rad: f64,
    min_embed_m: f64,
) -> f64 {
    let radius = trunk_radius_m.max(0.0);
    let embed = min_embed_m.max(0.0);
    let slope_factor = slope_rad.tan().abs().min(1.5);
    center_y - radius * slope_factor - embed
}

// ─────────────────────────────────────────────────────────────────────────────
// 5. Deterministic Tree Proximity Halo (Tussocks & Leaf Litter)
// ─────────────────────────────────────────────────────────────────────────────

/// Deterministic SplitMix64 PRNG (zero external crates, identical on wasm32 & native).
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    #[inline]
    fn new(seed: u64) -> Self {
        // Avoid the degenerate all-zero seed state.
        Self {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform `f64` in `[0.0, 1.0)`.
    #[inline]
    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / ((1u64 << 53) as f64))
    }
}

/// Deterministically generate `4..=8` micro-grid proximity placements around a tree trunk
/// (`r` in `[trunk_r + 0.45 ..= trunk_r + 2.2]`) for shade-tolerant tussock grasses
/// (*Lomandra* / *Poa*) and leaf litter, automatically skipping any candidate that falls
/// inside `exclusion`.
///
/// Each returned element is `[world_x, world_z, yaw_rad]` in Local ENU metres / radians.
pub fn generate_tree_proximity_halo(
    tree_x: f64,
    tree_z: f64,
    trunk_r: f64,
    seed: u64,
    exclusion: &ExclusionMask,
) -> Vec<[f64; 3]> {
    let mut rng = SplitMix64::new(seed);
    let count = 4 + (rng.next_u64() % 5) as usize; // 4..=8 inclusive
    let base_angle = rng.next_f64() * TAU;
    let sector = TAU / (count as f64);

    let r_min = trunk_r.max(0.0) + 0.45;
    let r_max = trunk_r.max(0.0) + 2.2;
    let r_span = r_max - r_min;

    let mut placements = Vec::with_capacity(count);
    for i in 0..count {
        let jitter = (rng.next_f64() - 0.5) * sector * 0.65;
        let angle = base_angle + (i as f64) * sector + jitter;
        let r = r_min + rng.next_f64() * r_span;
        let yaw = rng.next_f64() * TAU;

        let px = tree_x + r * angle.cos();
        let pz = tree_z + r * angle.sin();
        if !exclusion.is_excluded(px, pz) {
            placements.push([px, pz, yaw]);
        }
    }

    placements
}

// ─────────────────────────────────────────────────────────────────────────────
// 6. Unit Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, PI};

    #[test]
    fn resolve_asset_epistemic_decodes_q42_tokens_and_emf_schema_134() {
        for tok in ["EMPIRICAL", "measured-gis", "CalibratedMeasurement"] {
            let cls = resolve_asset_epistemic(Some(tok), None);
            assert_eq!(cls, EpistemicClass::Empirical, "expected Empirical for {tok}");
            assert_eq!(cls.label(), "EMPIRICAL");
            assert!(cls.is_objective_base_coat());
        }

        for tok in ["HYPOTHESIS", "proposal"] {
            let cls = resolve_asset_epistemic(Some(tok), None);
            assert_eq!(cls, EpistemicClass::Hypothesis);
            assert_eq!(cls.label(), "HYPOTHESIS");
        }

        let cf = resolve_asset_epistemic(Some("COUNTERFACTUAL"), None);
        assert_eq!(cf, EpistemicClass::Counterfactual);
        assert_eq!(cf.label(), "COUNTERFACTUAL");

        let fic = resolve_asset_epistemic(None, Some(7));
        assert_eq!(fic, EpistemicClass::Fictional);
        assert_eq!(fic.label(), "FICTIONAL");
        assert!(fic.is_segregated_fiction());

        let fallback = resolve_asset_epistemic(Some("unrecognized-token"), None);
        assert_eq!(fallback, EpistemicClass::ModelEstimate);
        assert_eq!(fallback.label(), "MODEL ESTIMATE");
    }

    #[test]
    fn ocs_grid_anchor_roundtrips_wgs84_and_local_enu() {
        let anchor = OcsGridAnchor::from_graph_record(-35.3247, 148.9438, 494.0, 16)
            .expect("valid graph anchor");
        assert!(OcsGridAnchor::from_graph_record(95.0, 148.9, 0.0, 16).is_err());
        let origin = anchor.wgs84_to_local_xz(anchor.lat_deg, anchor.lon_deg);
        assert!(origin[0].abs() < 1.0e-9);
        assert!(origin[1].abs() < 1.0e-9);

        // Moving 120 m East (+X) and 85 m North (-Z)
        let (lat, lon) = anchor.local_xz_to_wgs84(120.0, -85.0);
        assert!(lat > anchor.lat_deg);
        assert!(lon > anchor.lon_deg);
        let [x, z] = anchor.wgs84_to_local_xz(lat, lon);
        assert!((x - 120.0).abs() < 1.0e-6);
        assert!((z - (-85.0)).abs() < 1.0e-6);
        assert!(anchor.hilbert_cell_span_m() > 0.0);
    }

    #[test]
    fn parent_socket_mount_rotates_and_gates_visibility_on_camp_deployed() {
        let mount = ParentSocketMount::from_socket_descriptor(
            "parent-camper",
            "child-terminal",
            [0.0, 2.71, -0.35],
            0.0,
            true,
        );

        // Deployed at yaw = 0: direct translation of [0.0, 2.71, -0.35]
        let deployed_0 = mount.resolve(10.0, 2.0, 20.0, 0.0, 0.0, 0.0, true);
        assert!(deployed_0.visible);
        assert!((deployed_0.position[0] - 10.0).abs() < 1.0e-9);
        assert!((deployed_0.position[1] - 4.71).abs() < 1.0e-9);
        assert!((deployed_0.position[2] - 19.65).abs() < 1.0e-9);

        // Deployed at yaw = +90 deg (+PI/2): local [0, 2.71, -0.35] rotates to [-0.35, 2.71, 0.0]
        let deployed_90 = mount.resolve(10.0, 2.0, 20.0, FRAC_PI_2, 0.0, 0.0, true);
        assert!(deployed_90.visible);
        assert!((deployed_90.position[0] - 9.65).abs() < 1.0e-9);
        assert!((deployed_90.position[1] - 4.71).abs() < 1.0e-9);
        assert!((deployed_90.position[2] - 20.0).abs() < 1.0e-9);

        // Deployed at yaw = 180 deg (PI): local [0, 2.71, -0.35] rotates to [0.0, 2.71, +0.35]
        let deployed_180 = mount.resolve(10.0, 2.0, 20.0, PI, 0.0, 0.0, true);
        assert!(deployed_180.visible);
        assert!((deployed_180.position[0] - 10.0).abs() < 1.0e-9);
        assert!((deployed_180.position[1] - 4.71).abs() < 1.0e-9);
        assert!((deployed_180.position[2] - 20.35).abs() < 1.0e-9);

        // Hitched / packed: stowed cleanly (visible == false)
        let stowed = mount.resolve(10.0, 2.0, 20.0, FRAC_PI_2, 0.0, 0.0, false);
        assert!(!stowed.visible);
        assert_eq!(stowed.position, deployed_90.position);
    }

    #[test]
    fn slope_grounded_y_embeds_on_flat_and_25_degree_slopes() {
        // Flat ground: only min_embed_m applied
        let flat_y = slope_grounded_y(12.5, 0.40, 0.0, 0.08);
        assert!((flat_y - 12.42).abs() < 1.0e-9);

        // 25-degree slope: center_y - r * tan(25 deg) - min_embed_m
        let slope_25 = 25.0_f64.to_radians();
        let expected_25 = 12.5 - 0.40 * slope_25.tan() - 0.08;
        let grounded_25 = slope_grounded_y(12.5, 0.40, slope_25, 0.08);
        assert!((grounded_25 - expected_25).abs() < 1.0e-9);
        assert!(grounded_25 < flat_y);

        // Steep cliff (> 60 deg): tan clamped to 1.5 so trunk never sinks to infinity
        let cliff = 80.0_f64.to_radians();
        let expected_cliff = 12.5 - 0.40 * 1.5 - 0.08;
        assert!((slope_grounded_y(12.5, 0.40, cliff, 0.08) - expected_cliff).abs() < 1.0e-9);
    }

    #[test]
    fn exclusion_mask_blocks_pads_slabs_and_roads() {
        let mut mask = ExclusionMask::new();
        mask.add_circle(5.0, 5.0, 2.5, "cotter-dome-tent-a");
        mask.add_rect(20.0, 10.0, 3.0, 2.0, 0.0, "cotter-bbq-shelter-slab");
        mask.add_road_segment(-10.0, 0.0, 30.0, 0.0, 2.2, "cotter-access-road");

        assert_eq!(mask.zone_count(), 3);
        // Inside tent circle
        assert!(mask.is_excluded(6.0, 5.5));
        // Inside BBQ concrete slab
        assert!(mask.is_excluded(22.5, 11.5));
        // Inside road corridor
        assert!(mask.is_excluded(12.0, 1.5));
        // Clear open grassy ground
        assert!(!mask.is_excluded(12.0, 15.0));
        // Clearance check near road edge
        assert!(!mask.is_excluded(12.0, 2.5));
        assert!(mask.is_excluded_with_clearance(12.0, 2.5, 0.5));
    }

    #[test]
    fn tree_proximity_halo_is_deterministic_and_respects_exclusion() {
        let empty = ExclusionMask::new();
        let trunk_r = 0.35;
        let halo_a = generate_tree_proximity_halo(10.0, -4.0, trunk_r, 42_007, &empty);
        let halo_b = generate_tree_proximity_halo(10.0, -4.0, trunk_r, 42_007, &empty);

        // Strict determinism
        assert_eq!(halo_a, halo_b);
        assert!((4..=8).contains(&halo_a.len()));

        // Every point lies strictly within [trunk_r + 0.45 ..= trunk_r + 2.2]
        let r_min = trunk_r + 0.45 - 1.0e-9;
        let r_max = trunk_r + 2.2 + 1.0e-9;
        for &[px, pz, yaw] in &halo_a {
            let r = (px - 10.0).hypot(pz - (-4.0));
            assert!(r >= r_min && r <= r_max, "radius {r} out of bounds");
            assert!((0.0..TAU).contains(&yaw));
        }

        // Partial exclusion (road right next to the tree)
        let mut partial = ExclusionMask::new();
        partial.add_rect(11.5, -4.0, 2.0, 4.0, 0.0, "camper-pad");
        let filtered = generate_tree_proximity_halo(10.0, -4.0, trunk_r, 42_007, &partial);
        assert!(filtered.len() < halo_a.len());
        for &[px, pz, _] in &filtered {
            assert!(!partial.is_excluded(px, pz));
        }

        // Full exclusion covering the tree yields zero placements
        let mut full = ExclusionMask::new();
        full.add_circle(10.0, -4.0, 5.0, "bbq-plaza");
        let none = generate_tree_proximity_halo(10.0, -4.0, trunk_r, 42_007, &full);
        assert!(none.is_empty());
    }

    #[test]
    fn bitemporal_cell_epistemic_confidence_distinguishes_lidar_historical_and_scenario() {
        let clk_2026 = BitemporalEarthClock::from_legacy_epoch("present", 1_798_000_000);
        assert_eq!(
            evaluate_cell_epistemic_confidence(&clk_2026, true, 1.0),
            EpistemicConfidence::SurveyedLidar
        );
        assert_eq!(
            evaluate_cell_epistemic_confidence(&clk_2026, false, 0.0),
            EpistemicConfidence::HistoricalReconstruction
        );

        let clk_1834 = BitemporalEarthClock::from_legacy_epoch("1834", 1_798_000_000);
        let hist = evaluate_cell_epistemic_confidence(&clk_1834, true, 0.0);
        assert_eq!(hist, EpistemicConfidence::HistoricalReconstruction);
        assert_eq!(hist.to_epistemic_class(), EpistemicClass::ModelEstimate);

        let clk_2050 = BitemporalEarthClock::from_legacy_epoch("2050", 1_798_000_000);
        let proj = evaluate_cell_epistemic_confidence(&clk_2050, true, 1.0);
        assert_eq!(proj, EpistemicConfidence::ScenarioProjection);
        assert_eq!(proj.to_epistemic_class(), EpistemicClass::Counterfactual);

        let clk_drought = clk_2026.with_branch(ScenarioBranch::DroughtStressRegime);
        assert_eq!(
            evaluate_cell_epistemic_confidence(&clk_drought, true, 1.0),
            EpistemicConfidence::ScenarioProjection
        );
    }
}
