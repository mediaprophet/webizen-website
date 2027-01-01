// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Live epistemic, bitemporal, WGS84/OCS placement semantics registry and visibility policy.

use super::classification::EpistemicClass;
use super::spatial::{ExclusionMask, ExclusionZone, OcsGridAnchor, ParentSocketMount};
use super::super::plenum_world::ScenarioBranch;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Semantic, epistemic, bitemporal, and spatial anchor record for a placed entity or asset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlacementSemanticRecord {
    pub placement_id: String,
    pub epistemic_class: EpistemicClass,
    pub scenario_branch: Option<ScenarioBranch>,
    pub valid_from_year: Option<i64>,
    pub valid_to_year: Option<i64>,
    /// Optional WGS84 `(lat_deg, lon_deg, elev_m)` anchor overriding baked local offsets.
    pub wgs84: Option<[f64; 3]>,
    pub ocs_frame_id: Option<String>,
    pub parent_socket: Option<ParentSocketMount>,
}

/// Active visibility filter across the 5 epistemic classes and optional scenario branch override.
///
/// By default, objective and analytical layers (`Empirical`, `ModelEstimate`, `Hypothesis`,
/// `Counterfactual`) are visible while `Fictional` stays segregated (`false`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpistemicVisibilityPolicy {
    pub empirical: bool,
    pub model_estimate: bool,
    pub hypothesis: bool,
    pub counterfactual: bool,
    pub fictional: bool,
    pub scenario_branch_override: Option<ScenarioBranch>,
}

impl Default for EpistemicVisibilityPolicy {
    fn default() -> Self {
        Self {
            empirical: true,
            model_estimate: true,
            hypothesis: true,
            counterfactual: true,
            fictional: false,
            scenario_branch_override: None,
        }
    }
}

impl EpistemicVisibilityPolicy {
    pub const fn allows(&self, cls: EpistemicClass) -> bool {
        match cls {
            EpistemicClass::Empirical => self.empirical,
            EpistemicClass::ModelEstimate => self.model_estimate,
            EpistemicClass::Hypothesis => self.hypothesis,
            EpistemicClass::Counterfactual => self.counterfactual,
            EpistemicClass::Fictional => self.fictional,
        }
    }
}

thread_local! {
    static PLACEMENT_SEMANTICS: RefCell<BTreeMap<String, PlacementSemanticRecord>> =
        const { RefCell::new(BTreeMap::new()) };
    static ACTIVE_EPISTEMIC_POLICY: RefCell<EpistemicVisibilityPolicy> =
        RefCell::new(EpistemicVisibilityPolicy::default());
    static ACTIVE_EXCLUSION_MASK: RefCell<ExclusionMask> =
        RefCell::new(ExclusionMask::new());
}

/// Parse a `.q42` / `.n3` / URL scenario branch token into [`ScenarioBranch`].
pub fn parse_scenario_branch_token(raw: &str) -> Option<ScenarioBranch> {
    let norm = raw.trim().to_ascii_lowercase().replace('-', "_");
    match norm.as_str() {
        "empirical" | "empirical_baseline" | "baseline" => {
            Some(ScenarioBranch::EmpiricalBaseline)
        }
        "cooperative" | "cooperative_commons_2050" | "nearfuture" | "near_future" => {
            Some(ScenarioBranch::CooperativeCommons2050)
        }
        "drought" | "drought_stress_regime" => Some(ScenarioBranch::DroughtStressRegime),
        "flood" | "storm_flood_regime" => Some(ScenarioBranch::StormFloodRegime),
        _ => {
            let suffix = norm.strip_prefix("counterfactual:")?;
            let id = suffix.trim().parse::<u16>().ok()?;
            Some(ScenarioBranch::Counterfactual(id))
        }
    }
}

/// Project a WGS84 `(lat_deg, lon_deg, elev_m)` coordinate into local ENU `[x, y, z]` metres
/// relative to `(anchor_lat, anchor_lon, anchor_elev_m)`, returning `None` if invalid or non-finite.
pub fn resolve_wgs84_to_local_enu(
    lat_deg: f64,
    lon_deg: f64,
    elev_m: f64,
    anchor_lat: f64,
    anchor_lon: f64,
    anchor_elev_m: f64,
) -> Option<[f64; 3]> {
    if !lat_deg.is_finite()
        || !lon_deg.is_finite()
        || !elev_m.is_finite()
        || !(-90.0..=90.0).contains(&lat_deg)
        || !(-180.0..=180.0).contains(&lon_deg)
    {
        return None;
    }
    let anchor = OcsGridAnchor::from_graph_record(anchor_lat, anchor_lon, anchor_elev_m, 16).ok()?;
    let enu = anchor.wgs84_to_local_xyz(lat_deg, lon_deg, elev_m);
    if enu.iter().all(|v| v.is_finite()) {
        Some(enu)
    } else {
        None
    }
}

pub fn register_placement_semantics(record: PlacementSemanticRecord) {
    PLACEMENT_SEMANTICS.with(|m| {
        m.borrow_mut().insert(record.placement_id.clone(), record);
    });
}

pub fn placement_semantics(placement_id: &str) -> Option<PlacementSemanticRecord> {
    PLACEMENT_SEMANTICS.with(|m| m.borrow().get(placement_id).cloned())
}

pub fn set_epistemic_policy(policy: EpistemicVisibilityPolicy) {
    ACTIVE_EPISTEMIC_POLICY.with(|p| {
        *p.borrow_mut() = policy;
    });
}

pub fn active_epistemic_policy() -> EpistemicVisibilityPolicy {
    ACTIVE_EPISTEMIC_POLICY.with(|p| *p.borrow())
}

pub fn register_exclusion_zone(zone: ExclusionZone) {
    ACTIVE_EXCLUSION_MASK.with(|m| {
        let mut mask = m.borrow_mut();
        match zone {
            ExclusionZone::Circle {
                cx,
                cz,
                radius_m,
                label,
            } => mask.add_circle(cx, cz, radius_m, label),
            ExclusionZone::Rect {
                cx,
                cz,
                half_w,
                half_d,
                yaw_rad,
                label,
            } => mask.add_rect(cx, cz, half_w, half_d, yaw_rad, label),
            ExclusionZone::RoadSegment {
                ax,
                az,
                bx,
                bz,
                half_width_m,
                label,
            } => mask.add_road_segment(ax, az, bx, bz, half_width_m, label),
        }
    });
}

pub fn is_excluded_by_semantics(x: f64, z: f64) -> bool {
    ACTIVE_EXCLUSION_MASK.with(|m| m.borrow().is_excluded(x, z))
}

/// Evaluate whether `placement_id` is visible under the active [`EpistemicVisibilityPolicy`],
/// optional `active_year`, and `active_branch`.
///
/// Unregistered placements return `true` for backward compatibility.
pub fn is_placement_epistemically_visible(
    placement_id: &str,
    active_year: Option<f64>,
    active_branch: ScenarioBranch,
) -> bool {
    let policy = active_epistemic_policy();
    PLACEMENT_SEMANTICS.with(|m| {
        let map = m.borrow();
        let Some(rec) = map.get(placement_id) else {
            return true;
        };
        if !policy.allows(rec.epistemic_class) {
            return false;
        }
        let effective_branch = policy.scenario_branch_override.unwrap_or(active_branch);
        if let Some(required_branch) = rec.scenario_branch {
            if !rec.epistemic_class.is_objective_base_coat() && required_branch != effective_branch
            {
                return false;
            }
        }
        if let Some(year) = active_year.filter(|y| y.is_finite()) {
            if rec.valid_from_year.is_some_and(|fy| year < fy as f64) {
                return false;
            }
            if rec.valid_to_year.is_some_and(|ty| year > ty as f64) {
                return false;
            }
        }
        true
    })
}

pub fn epistemic_placement_telemetry_json(
    active_year: f64,
    active_branch: ScenarioBranch,
) -> serde_json::Value {
    let policy = active_epistemic_policy();
    let effective_branch = policy.scenario_branch_override.unwrap_or(active_branch);
    let exclusion_zone_count = ACTIVE_EXCLUSION_MASK.with(|m| m.borrow().zone_count());
    let (
        total,
        visible,
        empirical,
        model_estimate,
        hypothesis,
        counterfactual,
        fictional,
        wgs84_anchored_count,
        ocs_frame_anchored_count,
        bitemporal_bounded_count,
    ) = PLACEMENT_SEMANTICS.with(|m| {
        let map = m.borrow();
        let mut vis = 0usize;
        let mut emp = 0usize;
        let mut mod_e = 0usize;
        let mut hyp = 0usize;
        let mut cf = 0usize;
        let mut fic = 0usize;
        let mut wgs = 0usize;
        let mut ocs = 0usize;
        let mut bitemp = 0usize;
        for rec in map.values() {
            match rec.epistemic_class {
                EpistemicClass::Empirical => emp += 1,
                EpistemicClass::ModelEstimate => mod_e += 1,
                EpistemicClass::Hypothesis => hyp += 1,
                EpistemicClass::Counterfactual => cf += 1,
                EpistemicClass::Fictional => fic += 1,
            }
            if rec.wgs84.is_some() {
                wgs += 1;
            }
            if rec.ocs_frame_id.is_some() {
                ocs += 1;
            }
            if rec.valid_from_year.is_some() || rec.valid_to_year.is_some() {
                bitemp += 1;
            }
            if is_placement_epistemically_visible(
                &rec.placement_id,
                Some(active_year),
                effective_branch,
            ) {
                vis += 1;
            }
        }
        (
            map.len(),
            vis,
            emp,
            mod_e,
            hyp,
            cf,
            fic,
            wgs,
            ocs,
            bitemp,
        )
    });
    json!({
        "total_registered": total,
        "visible_count": visible,
        "counts_by_class": {
            "empirical": empirical,
            "model_estimate": model_estimate,
            "hypothesis": hypothesis,
            "counterfactual": counterfactual,
            "fictional": fictional,
        },
        "wgs84_anchored_count": wgs84_anchored_count,
        "ocs_frame_anchored_count": ocs_frame_anchored_count,
        "bitemporal_bounded_count": bitemporal_bounded_count,
        "exclusion_zone_count": exclusion_zone_count,
        "policy": policy,
        "active_year": active_year,
        "active_branch": effective_branch,
    })
}

#[cfg(test)]
pub fn reset_placement_semantics_for_test() {
    PLACEMENT_SEMANTICS.with(|m| m.borrow_mut().clear());
    ACTIVE_EPISTEMIC_POLICY.with(|p| *p.borrow_mut() = EpistemicVisibilityPolicy::default());
    ACTIVE_EXCLUSION_MASK.with(|m| *m.borrow_mut() = ExclusionMask::new());
}
