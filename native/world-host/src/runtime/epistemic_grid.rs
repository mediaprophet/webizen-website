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

use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// WGS84 semi-major axis in metres.
const WGS84_A_M: f64 = 6_378_137.0;
/// WGS84 flattening (`1 / 298.257223563`).
const WGS84_F: f64 = 1.0 / 298.257_223_563;
/// WGS84 first eccentricity squared (`e^2 = f * (2 - f)`).
const WGS84_E2: f64 = WGS84_F * (2.0 - WGS84_F);

/// Canonical Starlink Mini roof mount offset in the 1980s Jayco vintage camper's local frame
/// (`+X = starboard/right`, `+Y = up`, `+Z = aft/rear`, metres).
pub const JAYCO_1980S_STARLINK_ROOF_SOCKET: [f64; 3] = [0.0, 2.71, -0.35];

/// Canonical Cotter Reserve WGS84 OCS grid origin (ACT, Australia).
pub const COTTER_RESERVE_ANCHOR: OcsGridAnchor = OcsGridAnchor::new(-35.3247, 148.9438, 494.0, 16);

// ─────────────────────────────────────────────────────────────────────────────
// 1. Epistemic Classification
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
}

/// Deterministically classify an asset identifier into its [`EpistemicClass`].
///
/// Unrecognized identifiers default conservatively to [`EpistemicClass::ModelEstimate`] so
/// unverified assets are never falsely elevated to [`EpistemicClass::Empirical`].
pub fn classify_asset_epistemic(asset_id: &str) -> EpistemicClass {
    let id = asset_id.trim().to_ascii_lowercase();

    // Fictional realm segregation checked first so thruster/space-taxi variants never leak
    // into empirical or hypothesis layers.
    if id.starts_with("ocs-star-taxi")
        || id.contains("thruster")
        || id.starts_with("space-taxi")
    {
        return EpistemicClass::Fictional;
    }

    if id.starts_with("counterfactual-") {
        return EpistemicClass::Counterfactual;
    }

    if id.starts_with("poiesis-community-")
        || id.starts_with("civics-")
        || id.starts_with("station-")
    {
        return EpistemicClass::Hypothesis;
    }

    if id.starts_with("car-passat-b7")
        || id == "jayco-1980s-vintage-camper"
        || id.starts_with("jayco-1980s-vintage-camper-")
        || id.starts_with("vintage-windup-camper")
        || id.starts_with("starlink-mini")
        || id.starts_with("solar-array")
        || id.starts_with("cotter-dome-tent")
        || id.starts_with("cotter-bbq-shelter")
        || id.starts_with("cotter-river-access-steps")
        || id == "habitat-terrain"
        || id.starts_with("habitat-terrain-")
        || id == "canberra-reference-terrain"
        || id.starts_with("canberra-reference-terrain-")
        || id.starts_with("explorer-")
        || id.starts_with("player-explorer-")
        || id.starts_with("field-studio-operator")
    {
        return EpistemicClass::Empirical;
    }

    if id.starts_with("eucalyptus")
        || id.starts_with("casuarina")
        || id.starts_with("anas-superciliosa")
        || id.starts_with("prototype-")
        || id.starts_with("lush-")
        || id.starts_with("cotter-dark-")
        || id.starts_with("kangaroo")
        || id.starts_with("magpie")
        || id.starts_with("ambient-")
    {
        return EpistemicClass::ModelEstimate;
    }

    EpistemicClass::ModelEstimate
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

    /// Canonical Starlink Mini roof socket on the 1980s Jayco vintage camper.
    pub fn jayco_starlink_roof() -> Self {
        Self::new(
            "jayco-1980s-vintage-camper",
            "starlink-mini-dish",
            JAYCO_1980S_STARLINK_ROOF_SOCKET,
            true,
        )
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
    fn classify_asset_epistemic_maps_all_domains() {
        let empirical_ids = [
            "car-passat-b7-wagon",
            "jayco-1980s-vintage-camper",
            "vintage-windup-camper-01",
            "starlink-mini-dish",
            "solar-array-folding",
            "cotter-dome-tent-a",
            "cotter-bbq-shelter-north",
            "cotter-river-access-steps-01",
            "habitat-terrain",
            "canberra-reference-terrain",
            "explorer-01",
            "player-explorer-main",
            "field-studio-operator-1",
        ];
        for id in empirical_ids {
            let cls = classify_asset_epistemic(id);
            assert_eq!(cls, EpistemicClass::Empirical, "expected Empirical for {id}");
            assert_eq!(cls.label(), "EMPIRICAL");
            assert!(cls.is_objective_base_coat());
        }

        let hypothesis_ids = [
            "poiesis-community-hall",
            "civics-assembly-deck",
            "station-hydrology-01",
        ];
        for id in hypothesis_ids {
            let cls = classify_asset_epistemic(id);
            assert_eq!(
                cls,
                EpistemicClass::Hypothesis,
                "expected Hypothesis for {id}"
            );
            assert_eq!(cls.label(), "HYPOTHESIS");
        }

        let fictional_ids = ["ocs-star-taxi-mk1", "ion-thruster-pack", "space-taxi-02"];
        for id in fictional_ids {
            let cls = classify_asset_epistemic(id);
            assert_eq!(cls, EpistemicClass::Fictional, "expected Fictional for {id}");
            assert_eq!(cls.label(), "FICTIONAL");
            assert!(cls.is_segregated_fiction());
        }

        let model_estimate_ids = [
            "eucalyptus-blakelyi",
            "casuarina-cunninghamiana",
            "anas-superciliosa-pair",
            "prototype-grass-01",
            "lush-tussock-03",
            "cotter-dark-eucalypt",
            "kangaroo-eastern-grey",
            "magpie-gymnorhina",
            "ambient-river-cicada",
        ];
        for id in model_estimate_ids {
            let cls = classify_asset_epistemic(id);
            assert_eq!(
                cls,
                EpistemicClass::ModelEstimate,
                "expected ModelEstimate for {id}"
            );
            assert_eq!(cls.label(), "MODEL ESTIMATE");
        }

        let cf = classify_asset_epistemic("counterfactual-2050-drought");
        assert_eq!(cf, EpistemicClass::Counterfactual);
        assert_eq!(cf.label(), "COUNTERFACTUAL");
    }

    #[test]
    fn ocs_grid_anchor_roundtrips_wgs84_and_local_enu() {
        let anchor = COTTER_RESERVE_ANCHOR;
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
        let mount = ParentSocketMount::jayco_starlink_roof();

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
}
