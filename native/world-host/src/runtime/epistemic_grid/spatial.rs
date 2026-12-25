//! WGS84 OCS Grid Anchor, Exclusion Mask, and Parent-Child Socket Mount Resolver.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// WGS84 semi-major axis in metres.
const WGS84_A_M: f64 = 6_378_137.0;
/// WGS84 flattening (`1 / 298.257223563`).
const WGS84_F: f64 = 1.0 / 298.257_223_563;
/// WGS84 first eccentricity squared (`e^2 = f * (2 - f)`).
const WGS84_E2: f64 = WGS84_F * (2.0 - WGS84_F);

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
